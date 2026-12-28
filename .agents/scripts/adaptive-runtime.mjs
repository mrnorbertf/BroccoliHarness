import { handoffContext } from "./task-context.mjs";
import { pooled, withCapacity } from "./capacity.mjs";
import { validateUsage } from "./usage.mjs";
import { spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { lstatSync, mkdirSync, readFileSync, rmdirSync, rmSync, writeFileSync } from "node:fs";
import { attempt, currentCrew, ensure, sessionKey } from "./tasks.mjs";
import { changedPaths } from "./verification-plan.mjs";
import { plan, planningModelForStage } from "./plan.mjs";

const union = (...lists) => [...new Set(lists.flat().filter(Boolean))];
const levels = ["low", "medium", "high"];

// Keep only routing decisions in the checkpoint. Source excerpts stay local to planning.
export function adapt(state, root, options) {
	const previous = state.adaptive;
	const changed = previous ? changedPaths(root, state.verificationBase, state) : [];
	const inputs = options ?? previous.inputs;
	const result = plan({
		...inputs, workflow:state.workflow ?? inputs.workflow, source: previous ? undefined : inputs.source, root, id: state.change, goal: state.goal,
		failures: state.history.filter(e => e.action === "verify" && e.status === "blocked").length,
		route: state.route === "adaptive" ? inputs.route : state.route,
		files: union(inputs.files, changed), scopes: state.scope ?? [], roles: state.roles ?? [],
	});
	ensure(!result.blockers.length, result.blockers.join(". "));
	const risk = levels[Math.max(levels.indexOf(previous?.risk), levels.indexOf(result.risk))];
	const gates = union(previous?.gates, result.gates);
	const roles = union(state.roles, result.roles);
	const scopes = union(state.scope, result.scopes);
	const growing = previous && (result.workflow !== state.workflow || risk !== previous.risk || gates.length > previous.gates.length ||
		roles.length > (state.roles?.length ?? 0) || scopes.length > (state.scope?.length ?? 0));
	if (previous && !options) return growing;
	state.route = result.route;
	if (result.workflow) {
		state.workflow = result.workflow;
		state.extensionDigest = result.extensionDigest;
	}
	state.mode = result.mode;
	if (roles.length) state.roles = roles;
	if (scopes.length) state.scope = scopes;
	delete state.size;
	if (state.mode === "auto" || (state.mode === "solo" && risk === "low" && result.size === "small"))
		state.size = result.size;
	const origin = previous ?? result;
	state.adaptive = {
		inputs, risk, gates, agents: result.agents, skills: result.skills,
		effective: { route: result.route, mode: result.mode, size: result.size },
		...(origin.recommendation && { recommendation: origin.recommendation, deviations: origin.deviations }),
	};
	return growing;
}

export function handoff(state, revision, root, args = []) {
	ensure(!args.length || (args[0] === "--context" && args.length <= 2 &&
		(args.length === 1 || /^[a-f0-9]{64}$/.test(args[1]))), "workflow handoff ID [--context [KEY]]");
	const { change, stage, status, goal, next, adaptive, history } = state;
	const event = history.at(-1);
	const peer = stage === "verify" && event?.stage === stage && ["finish", "cancel"].includes(event.action);
	return { change, stage, status, goal, next, documents:state.documents, workflow:state.workflow, revision, attempt: attempt(state),
		agents: adaptive?.agents, gates: adaptive?.gates,
		planningModel: planningModelForStage(adaptive?.inputs?.planningModel, stage),
		recommendation: adaptive?.recommendation, effective: adaptive?.effective, deviations: adaptive?.deviations,
		crew: [...currentCrew(state).values()].map(({ agent, role, action }) => ({ agent, role, action })),
		context: args.length ? handoffContext(state, root, args[1]) : undefined,
		last: peer ? undefined : event?.result?.slice(0, 1800),
		stale: revision !== state.revision };
}

export function clientEvent(state, revision, args) {
	ensure(args.length === 1, "Expected one client event");
	const event = JSON.parse(args[0]);
	ensure(event && typeof event === "object" && !Array.isArray(event) &&
		Object.keys(event).every(key => ["id", "stage", "attempt", "action", "agent", "role", "result", "revision", "launchId", "usage"].includes(key)),
		"Invalid client event fields");
	const { id, stage, attempt: index, action, agent, role, result } = event;
	ensure(typeof id === "string" && /^[\w.:/-]{1,160}$/.test(id), "Expected a stable event ID");
	ensure(typeof agent === "string" || !["work", "finish", "cancel"].includes(action), "Expected an agent ID");
	ensure(action !== "work" || typeof role === "string", "Expected a role");
	ensure(action !== "pass" || agent === undefined || agent === "lead", "Only the lead can advance a stage");
	if (event.usage !== undefined) validateUsage(event.usage);
	const keys = [...Object.keys(event), ...Object.keys(event.usage ?? {})].sort();
	const digest = sessionKey(JSON.stringify(event, keys));
	const prior = state.history.find(item => item.eventId === id);
	if (prior) {
		ensure(prior.eventDigest === digest, "Conflicting event ID");
		return;
	}
	ensure(stage === state.stage && index === attempt(state), "Stale stage or attempt. Read handoff");
	ensure(typeof result === "string" && result.trim(), "Expected a client result");
	ensure(["work", "finish", "cancel", "block", "pass"].includes(action), "Unsupported client action");
	ensure(event.revision === revision || (!event.revision && ["cancel", "block"].includes(action)),
		"Stale or missing revision. Read handoff");
	if (action === "finish" || action === "cancel") {
		const launch = currentCrew(state).get(agent);
		ensure(launch?.action === "work" && launch.eventId, "Expected an active client launch");
		ensure(role === undefined || role === launch.role, "Client role differs from launch");
		const reused = state.history.slice(index + 1).some(item =>
			item !== launch && item.agent === agent && item.action === "work");
		ensure((!reused && event.launchId === undefined) || event.launchId === launch.eventId,
			"Expected launchId matching the active client launch");
	}
	const command = action === "work" ? [agent, role, result] :
		["finish", "cancel"].includes(action) ? [agent, result] : [result];
	return { action, command, eventId: id, eventDigest: digest, launchId: event.launchId, usage: event.usage };
}

// Serialize checkpoint read/modify/write across manual commands and client callbacks.
export function withWriter(args, run) {
	const [action, id] = args;
	if (!id || !/^[a-z][a-z0-9-]{0,62}$/.test(id) ||
		!["start", "event", "replan", "work", "finish", "cancel", "block", "resume", "reverify", "back",
			"reclassify", "pass", "verify", "focused", "observe", "merge"].includes(action)) return run(args);
	mkdirSync(".work", { recursive: true });
	if (pooled()) return withCapacity(args, run);
	const path = ".work/" + id + ".writer";
	try { writeFileSync(path, String(process.pid), { flag: "wx" }); }
	catch (error) {
		if (error.code === "EEXIST") throw new Error("Busy checkpoint. Check writer PID in " + path + " and retry");
		throw error;
	}
	try { return run(args); }
	finally { rmSync(path, { force: true }); }
}

// Consume an opt-in client stream. The caller captures the attempt and revision
// when producing each event, never when replaying it after an interruption.
function translate(id, row) {
	const { change, event_id, stage, attempt, revision, agent_id, agent_type, result } = row;
	ensure(change === id, "Wrong task in client stream");
	const actions = {
		SubagentStart: "work", SubagentCompleted: "finish", SubagentCancelled: "cancel",
		TaskBlocked: "block", StageSatisfied: "pass",
	};
	const type = row.hook_event_name ?? row.type;
	ensure(typeof type === "string" && Object.hasOwn(actions, type), "Unsupported client event");
	const action = actions[type];
	if (type.startsWith("Subagent")) ensure(agent_id && agent_id !== "lead", "Expected a specialist ID");
	if (action === "pass") ensure(agent_id === "lead", "Stage satisfaction requires lead approval");
	const event = { id: event_id, stage, attempt, revision, action, agent: agent_id, result };
	if (row.usage !== undefined) event.usage = validateUsage(row.usage);
	if (agent_type !== undefined) event.role = agent_type.replace(/^broccoli_/, "");
	if (action === "finish" || action === "cancel") event.launchId = row.launch_id;
	if (action === "work") {
		event.result ??= "Subagent launched";
	}
	return event;
}

async function stream(id) {
	const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
	let line = 0;
	for await (const raw of lines) {
		line++;
		if (!raw.trim()) continue;
		// Never forward prompts, tool arguments or arbitrary hook fields.
		let row;
		try { row = JSON.parse(raw); }
		catch { throw new Error("Invalid client JSON on line " + line); }
		const event = translate(id, row);
		const run = spawnSync(process.execPath,
			[".agents/scripts/workflow.mjs", "event", id, JSON.stringify(event)],
			{ stdio: ["ignore", "inherit", "inherit"] });
		ensure(run.status === 0, "Client stream stopped on line " + line);
	}
}

// Serialize recoveries so two readers of one dead PID cannot unlink a new writer.
function recover(id, pid) {
	ensure(/^[1-9]\d{0,8}$/.test(pid), "Expected the recorded local writer PID");
	const path = ".work/" + id + ".writer";
	const guard = path + ".recovery";
	mkdirSync(guard);
	try {
		ensure(lstatSync(path).isFile() && readFileSync(path, "utf8") === pid, "Writer changed");
		try { process.kill(Number(pid), 0); }
		catch (error) {
			if (error.code !== "ESRCH") throw error;
			rmSync(path);
			return;
		}
		throw new Error("Writer PID is still active");
	} finally { rmdirSync(guard); }
}

if (import.meta.main) {
	try {
		const [command, id, ...args] = process.argv.slice(2);
		ensure(id && /^[a-z][a-z0-9-]{0,62}$/.test(id), "Expected a task slug");
		if (command === "stream" && !args.length) await stream(id);
		else if (command === "recover" && args.length === 1) recover(id, args[0]);
		else throw new Error("Expected stream ID or recover ID PID");
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
