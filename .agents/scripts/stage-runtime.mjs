import { acceptanceIssue, completionIssue } from "./roadmap.mjs";
import { resolveExtensions, localPreferences } from "./extensions.mjs";
import { parse as parseToml } from "smol-toml";
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, readdirSync, mkdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { parseArgs } from "node:util";
import { join } from "node:path";
import { buildCard, snapshot } from "./cards.mjs";
import { execute } from "./codex-executor.mjs";
import { plan } from "./plan.mjs";
import { taskDirectory } from "./task-worktree.mjs";
import { attempt, currentCrew, ensure, loadTask, read, roleFor, roleGuide, taskStages, sessionKey } from "./tasks.mjs";
import { requiredRoles } from "./role-plan.mjs";

const json = path => JSON.parse(read(path));
function save(path, data) {
	const tmp = path + "." + randomUUID();
	writeFileSync(tmp, JSON.stringify(data, null, 2) + "\n", { flag: "wx", mode: 0o600 });
	renameSync(tmp, path);
}

// Compare the checkpoint inside the existing workflow writer lock.
function command(args, state, revision) {
	const env = { ...process.env };
	if (state) env.BROCCOLI_EXPECT = JSON.stringify([state.history.length, revision]);
	const p = spawnSync(process.execPath, [join(import.meta.dirname, "workflow.mjs"), ...args],
		{ encoding: "utf8", env, stdio:args[0]==="verify"?"inherit":"pipe", maxBuffer: 8 * 1024 ** 2 });
	if (p.status !== 0) throw new Error(p.error?.message || p.stderr || p.stdout || "Workflow failed");
	return p.stdout;
}
const current = id => JSON.parse(command(["handoff", id, "--context"]));

export function selectStrategy(policy, preview, requested) {
	const preferred = preview.workflow + "." + preview.risk;
	const key = preview.workflow && policy.weights[preferred] ? preferred : preview.route + "." + preview.risk;
	const weights = policy.weights[key] ?? policy.weights[preview.risk];
	ensure(Number.isSafeInteger(policy.version) && policy.version > 0 && weights, "Invalid strategy policy");
	const candidates = Object.entries(weights);
	ensure(candidates.length && candidates.every(([k,v]) => ["solo","double","team"].includes(k) &&
		Number.isFinite(v) && v >= 0), "Invalid strategy weights");
	const strategy = requested && requested !== "auto" ? requested :
		candidates.filter(([k,v]) => v && !(k === "double" && preview.route === "research"))
			.sort((a,b) => b[1] - a[1])[0]?.[0];
	ensure(["solo","double","team"].includes(strategy), "No eligible workflow strategy");
	ensure(strategy !== "double" || preview.route !== "research", "Double needs a verification stage");
	return { strategy, key, version: policy.version, weights };
}

function start(id, goal, options, dir) {
	const files = options.files?.split(",");
	const scopes = options.scope?.split(",");
	const preview = plan({ id, goal, files, scopes, workflow:options.workflow });
	ensure(!preview.blockers.length, preview.blockers.join(". "));
	const selection = selectStrategy(resolveExtensions().strategies, preview, options.strategy);
	const roles = new Set(preview.roles);
	if (selection.strategy === "double") roles.add("reviewer");
	const mode = selection.strategy === "team" ? "team" : "solo";
	const args = ["start", id, "adaptive", goal, "--mode", mode, "--source", "agent",
		"--reason", "Stage policy " + JSON.stringify(selection)];
	if (roles.size) args.push("--roles", [...roles].join(","));
	for (const name of ["files","scope","model","workflow"]) if (options[name]) args.push("--" + name, options[name]);
	const info = command(args);
	save(dir + "/task.json", { ...selection, id, goal, probes: options.probes ?? 0, choose: options.choose,
		gates: preview.gates, workflow:preview.workflow, route: preview.route, started: new Date().toISOString() });
	console.log(info.trim());
}

// A back or replan invalidates the target and its successors, even on identical files.
function accepted(state, dir) {
	const stages = taskStages(state);
	const records = new Map();
	for (const [i,event] of state.history.entries()) {
		if (event.status === "active" && ["pass","verify"].includes(event.action)) {
			const path = dir + "/" + i + ".json";
			const record = existsSync(path) ? json(path) : null;
			if (event.result.includes("[card:")) {
				ensure(record && event.result.includes("[card:"+sessionKey(JSON.stringify(record))+"]") &&
					record.revision === event.revision && record.stage === event.stage, "Missing or changed stage result");
				records.set(event.stage, record);
			}
			else records.set(event.stage, { stage:event.stage, summary:event.result.slice(0,1800), evidence:[], artifacts:[] });
		}
		if (["back","replan","reclassify"].includes(event.action)) {
			const next = state.history[i+1]?.stage ?? state.stage;
			for (const s of records.keys()) if (stages.indexOf(s) >= stages.indexOf(next)) records.delete(s);
		}
	}
	return [...records.values()].filter(r => stages.indexOf(r.stage) < stages.indexOf(state.stage));
}

function jobs(state,cwd) {
	const owner = roleFor(state.stage);
	const team = state.mode === "team" && owner !== "lead";
	const required = requiredRoles(state);
	const roles = required.map(role => ({ role, assigned:true, write:false }));
	// Enforce the narrower of the trusted policy and the worker tree's role.
	const guide = roleGuide(owner);
	const write = state.route !== "research" &&
		((state.stage === "discovery" && owner === "lead") ||
		(state.stage === "implement" && owner === "implementer")) &&
		[guide,join(cwd,guide)].every(path => parseToml(read(path)).sandbox_mode === undefined);
	const primary = { role:owner, assigned:team, write };
	// An independent reviewer can own verification in Double. Team still requires QA.
	return !team && state.stage === "verify" && required.includes("reviewer") ? roles : [...roles, primary];
}

function optionsFor(args) {
	const { values, positionals } = parseArgs({ args, allowPositionals:true, options:{
		...Object.fromEntries(["strategy","scope","workflow","files","budget","feedback","probes","pick","model"].map(k=>[k,{type:"string"}])),
		choose:{type:"boolean"},
	}});
	ensure(positionals.length <= 1, "Use a single quoted goal");
	const budget = Number(values.budget ?? localPreferences().budget ?? 16);
	const probes = Number(values.probes ?? 0);
	ensure(Number.isSafeInteger(budget) && budget > 0 && budget <= 64 && [0,2,3].includes(probes), "Invalid budget (1-64) or probes (0,2,3)");
	ensure(!values.choose || probes, "--choose requires probes");
	return { ...values, goal:positionals[0], budget, probes };
}

export async function runtime([action,id,...args], invoke = execute) {
	ensure(/^[a-z][a-z0-9-]{0,62}$/.test(id ?? ""), "Expected a task slug");
	ensure(!process.env.BROCCOLI_STAGE_WORKER, "Workers cannot dispatch workflows");
	ensure(action==="run" || args.length===0, "Preview and reflection accept only a task ID");
	const options = optionsFor(args);
	const dir = ".work/cards/" + id;
	for (const path of [".work",".work/cards",dir]) {
		if (!existsSync(path)) mkdirSync(path, { mode:0o700 });
		ensure(lstatSync(path).isDirectory(), "Unsafe card directory");
	}
	const lock = dir + "/runner";
	writeFileSync(lock, String(process.pid), {flag:"wx",mode:0o600});
	try {
		if (options.goal) {
			ensure(action === "run" && !existsSync(dir+"/task.json"), "Resume with run ID only");
			start(id, options.goal, options, dir);
		} else ensure(!options.workflow && !options.strategy && !options.scope && !options.files && !options.model && !options.probes,
			"Strategy, scope, files, model and probes are set at start");
		const initial = loadTask(id);
		if (action==="reflect") return console.log(JSON.stringify(reflect(initial,dir),null,2));
		const task = existsSync(dir+"/task.json") ? json(dir+"/task.json") :
			{ id, goal:initial.goal, strategy:initial.mode, probes:0 };
		ensure(task.goal === initial.goal, "Task goal changed");
		let budget = options.budget;
		while (true) {
			const state = loadTask(id);
			if (state.status === "done") {
				reflect(state,dir);
				return console.log("Delivered",id,dir,".work/reports/"+id+"/report.md");
			}
			if (state.status==="blocked" && options.feedback?.trim() && state.history.at(-1).action==="block") {
				command(["resume",id,options.feedback],state,current(id).revision);
				delete options.feedback;
				continue;
			}
			ensure(state.status === "active", "Resolve blocker and use workflow resume first");
			const cwd = taskDirectory(state,true);
			const handoff = current(id);
			const records = accepted(state,dir);
			const corrections = state.history.filter(e=>e.action==="resume" || e.action==="back").slice(-4)
				.map(e=>({stage:e.stage,reason:e.result.slice(0,1600)}));
			const lastBlock = state.history.findLast(e=>e.action==="block" && e.stage===state.stage);
			if (lastBlock) corrections.push({stage:state.stage,previous:lastBlock.result.slice(0,1600)});
			const step = dir + "/attempt-" + attempt(state);
			const marker = step + ".pending";
			const stage = state.stage;
			const queue = jobs(state,cwd);
			const card = role => ({
				...buildCard({cwd,state,handoff,records,role}), corrections,
				sandbox:queue.find(job=>job.role===role).write ? "workspace-write" : "read-only",
			});
			if (action === "card") return console.log(JSON.stringify(card(queue[0].role),null,2));
			ensure(state.worktree || state.route==="research", "Dispatch requires a task worktree");
			ensure(!existsSync(marker), "Uncertain dispatch. Inspect worker and worktree before recovery: " + marker);
			ensure(![...currentCrew(state).values()].some(job=>job.action==="work"), "An assignment is still active");
			const selection = step + ".alternatives.json";
			const model = handoff.planningModel ?? state.adaptive?.inputs.model;
			if (task.probes && ["requirements","design"].includes(stage) && !existsSync(selection)) {
				ensure(budget >= task.probes, "Insufficient probe budget");
				const base = card(roleFor(stage));
				const results = [];
				for (const probe of ["Minimal change","Alternative architecture","Failure-first plan"].slice(0,task.probes)) {
					const packet = {...buildCard({cwd,state,handoff,records,role:base.role,probe}),corrections};
					const result = await invoke({cwd,packet,write:false,model});
					ensure(result.status==="ready" && current(id).revision===handoff.revision, "Incomplete or stale alternative");
					results.push(result);
					budget--;
				}
				save(selection,{revision:handoff.revision,results});
			}
			let alternatives;
			if (existsSync(selection)) {
				const choices = json(selection);
				ensure(choices.revision===handoff.revision, "Stale alternatives");
				if (task.choose && !options.pick) return console.log("Select with --pick 1.."+choices.results.length, choices.results.map(r=>r.summary));
				alternatives = choices.results.map(r=>r.summary);
				if (options.pick) {
					const choice = alternatives[Number(options.pick)-1];
					ensure(choice, "Invalid selection");
					save(selection,{...choices,chosen:Number(options.pick)});
					alternatives = [choice];
					delete options.pick;
				}
			}
			let count = state.history.length;
			function checkpoint() {
				const now = loadTask(id);
				ensure(now.history.length===count && now.status==="active" && now.stage===stage &&
					attempt(now)===handoff.attempt, "Concurrent checkpoint change");
				return now;
			}
			const results = [];
			for (const {role,assigned,write} of queue) {
				const key = step + "." + role + ".json";
				let record = existsSync(key) ? json(key) : undefined;
				if (record?.status === "ready") {
					ensure(current(id).revision === record.revision, "Saved result no longer matches candidate");
					results.push(record);
					continue;
				}
				if (record) ensure(options.feedback?.trim(), "Provide --feedback after a demo or blocker");
				ensure(budget-- > 0, "Session budget reached. Continue with run " + id);
				const packet = card(role);
				if (alternatives) {
					packet.alternatives = alternatives;
					packet.instructions.push("Use the chosen proposal or compose the alternatives. Explain the decision.");
				}
				if (options.feedback) {
					packet.correction = { feedback: options.feedback, previous:record?.summary };
					delete options.feedback;
				}
				const agent = state.mode==="solo" && role!=="reviewer" ? "lead" : "worker-"+randomUUID();
				const intent = {stage,role,agent,write,attempt:packet.attempt,revision:packet.revision,
					input:sessionKey(JSON.stringify(packet))};
				if (assigned) {
					command(["work",id,agent,role,"Execute "+stage],checkpoint(),packet.revision);
					count++;
				}
				checkpoint();
				save(marker,intent);
				console.log(stage,role,write?"workspace-write":"read-only");
				const result = await invoke({cwd,packet,write,model});
				const live = current(id);
				ensure(live.stage===stage && live.attempt===packet.attempt && live.status==="active" &&
					(write || live.revision===packet.revision), "Stale dispatch");
				ensure(result.status!=="ready" || result.evidence.length, "Empty stage evidence");
				const frozen = packet.documents.filter(({path}) =>
					stage==="implement" || (stage==="design" && path.endsWith("/proposal.md")));
				ensure(JSON.stringify(snapshot(cwd,frozen.map(f=>f.path)))===JSON.stringify(frozen),
					"Approved requirements changed. Return to the owning stage");
				const artifacts = snapshot(cwd,result.artifacts);
				record = {...intent,...result,artifacts,revision:live.revision};
				save(key,record);
				if (assigned) {
					command([result.status==="ready"?"finish":"cancel",id,agent,result.summary],checkpoint(),live.revision);
					count++;
				}
				checkpoint();
				rmSync(marker);
				if (result.status!=="ready") {
					command(["block",id,result.status+" "+result.summary],checkpoint(),live.revision);
					return console.log(result.status,result.summary,result.artifacts);
				}
				results.push(record);
			}
			const live = checkpoint();
			const revision = results.at(-1).revision;
			const summary = results.map(r=>r.summary).join("\n");
			const evidence = results.flatMap(r=>r.evidence);
			const ref = randomUUID();
			const item = {id:ref,stage,summary,evidence,artifacts:results.flatMap(r=>r.artifacts),revision};
			save(dir+"/"+live.history.length+".json",item);
			const transition = [stage==="verify"?"verify":"pass",id,"[card:"+sessionKey(JSON.stringify(item))+"] "+summary.slice(0,1800)+" "+evidence.join(" ").slice(0,1600)];
			if (state.scope?.includes("ui") && ["design","verify","findings"].includes(stage))
				transition.push("--ds", results.at(-1).evidence.find(line => line.startsWith("DESIGN:"))?.slice(7).trim() ?? "");
			command(transition,live,revision);
		}
	} finally { rmSync(lock,{force:true}); }
}

// Retain the counterfactuals locally. Only an observed run can supply outcome data.
function reflect(state, dir) {
	const stages = [], alternatives = [];
	for (const file of readdirSync(dir).sort()) {
		if (!/^attempt-\d+\.[a-z]+\.json$/.test(file)) continue;
		const record = json(join(dir,file));
		if (file.endsWith(".alternatives.json")) {
			for (const [i,result] of record.results.entries())
				alternatives.push({file,selected:record.chosen ? i+1===record.chosen : null,proposal:result.summary,usage:result.usage});
		} else {
			const {stage,role,attempt,status,revision,summary,usage} = record;
			stages.push({stage,role,attempt,status,revision,summary,usage});
		}
	}
	const task = existsSync(dir+"/task.json") ? json(dir+"/task.json") : {};
	const returns = state.history.filter(e=>["block","back","replan"].includes(e.action) || e.status==="blocked")
		.map(e=>({stage:e.stage,reason:e.result}));
	const invalid = state.status === "done" && completionIssue(state);
	const report = { task, status:invalid ? "blocked" : state.status, revision:state.revision, stages, alternatives, returns,
		sessions:stages.length+alternatives.length, verified:!invalid && state.status !== "blocked" && !acceptanceIssue(state, state.revision, state.status === "done") };
	save(dir+"/reflection.json",report);
	return report;
}
