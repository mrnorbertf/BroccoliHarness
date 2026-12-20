import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { attempt, currentCrew, ensure, sessionKey } from "./tasks.mjs";
import { changedPaths } from "./verification-plan.mjs";
import { plan } from "./plan.mjs";

const union = (...lists) => [...new Set(lists.flat().filter(Boolean))];
const levels = ["low", "medium", "high"];

// Keep only routing decisions in the checkpoint. Source excerpts stay local to planning.
export function adapt(state, root, options) {
	const previous = state.adaptive;
	const changed = previous ? changedPaths(root, state.verificationBase, state) : [];
	const inputs = options ?? previous.inputs;
	const result = plan({
		...inputs, root, id: state.change, goal: state.goal,
		failures: state.history.filter(e => e.action === "verify" && e.status === "blocked").length,
		route: state.route === "adaptive" ? inputs.route : state.route,
		files: union(inputs.files, changed), scopes: state.scope ?? [], roles: state.roles ?? [],
	});
	ensure(!result.blockers.length, result.blockers.join(". "));
	const risk = levels[Math.max(levels.indexOf(previous?.risk), levels.indexOf(result.risk))];
	const gates = union(previous?.gates, result.gates);
	const roles = union(state.roles, result.roles);
	const scopes = union(state.scope, result.scopes);
	const growing = previous && (risk !== previous.risk || gates.length > previous.gates.length ||
		roles.length > (state.roles?.length ?? 0) || scopes.length > (state.scope?.length ?? 0));
	if (previous && !options) return growing;
	state.route = result.route;
	state.mode = result.mode;
	if (roles.length) state.roles = roles;
	if (scopes.length) state.scope = scopes;
	delete state.size;
	if (state.mode === "auto" || (state.mode === "solo" && risk === "low" && result.size === "small"))
		state.size = result.size;
	state.adaptive = { inputs, risk, gates, agents: result.agents, skills: result.skills };
	return growing;
}

export function handoff(state, revision) {
	const { change, stage, status, goal, next, adaptive, history } = state;
	return { change, stage, status, goal, next, revision, attempt: attempt(state),
		agents: adaptive?.agents, gates: adaptive?.gates,
		crew: [...currentCrew(state).values()].map(({ agent, role, action }) => ({ agent, role, action })),
		last: history.at(-1)?.result, stale: revision !== state.revision };
}

export function clientEvent(state, revision, args) {
	ensure(args.length === 1, "Expected one client event");
	const event = JSON.parse(args[0]);
	ensure(event && typeof event === "object" && !Array.isArray(event) &&
		Object.keys(event).every(key => ["id", "stage", "attempt", "action", "agent", "role", "result", "revision"].includes(key)),
		"Invalid client event fields");
	const { id, stage, attempt: index, action, agent, role, result } = event;
	ensure(typeof id === "string" && /^[\w.:/-]{1,160}$/.test(id), "Expected a stable event ID");
	ensure(typeof agent === "string" || !["work", "finish", "cancel"].includes(action), "Expected an agent ID");
	ensure(action !== "work" || typeof role === "string", "Expected a role");
	ensure(action !== "pass" || agent === undefined || agent === "lead", "Only the lead can advance a stage");
	const digest = sessionKey(JSON.stringify(event, Object.keys(event).sort()));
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
	const command = action === "work" ? [agent, role, result] :
		["finish", "cancel"].includes(action) ? [agent, result] : [result];
	return { action, command, eventId: id, eventDigest: digest };
}

// Serialize checkpoint read/modify/write across manual commands and client callbacks.
export function withWriter(args, run) {
	const [action, id] = args;
	if (!id || !/^[a-z][a-z0-9-]{0,62}$/.test(id) ||
		!["start", "event", "replan", "work", "finish", "cancel", "block", "resume", "back",
			"reclassify", "pass", "verify", "focused", "merge"].includes(action)) return run(args);
	mkdirSync(".work", { recursive: true });
	const path = ".work/" + id + ".writer";
	try { writeFileSync(path, String(process.pid), { flag: "wx" }); }
	catch (error) {
		if (error.code === "EEXIST") throw new Error("Busy checkpoint. Check writer PID in " + path + " and retry");
		throw error;
	}
	try { return run(args); }
	finally { rmSync(path, { force: true }); }
}
