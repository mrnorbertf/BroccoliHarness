import { captureLegacy, legacyIssue, legacyDebt } from "./legacy.mjs";
import { applicationRequired } from "./application-proof.mjs";
import { preserveChecks, readAdoption } from "./adopted.mjs";
import { expectationDigest, recordFailure, reviewExpectations } from "./expectations.mjs";
import { verifyBatch, peerDelivery } from "./batch.mjs";
import { approveDocuments, evidenceGraph } from "./artifacts.mjs";
import { resolveExtensions } from "./extensions.mjs";
import { validateChecks } from "./check-inventory.mjs";
import { observe, preview, qaHandoff, recover } from "./qa.mjs";
import { admit, checkQueuedEvent, withdraw } from "./capacity.mjs";
import { adapt, clientEvent, handoff, withWriter } from "./adaptive-runtime.mjs";
import { cleanupTree, createTree, sweepTrees, taskDirectory } from "./task-worktree.mjs";
import { planFor, implementationPlan, implementationBaseline, inheritedPaths } from "./verification-plan.mjs";
import { readScenarios } from "./scenario-evidence.mjs";
import { quickCheck, verifyTask } from "./verification.mjs";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	existsSync,
	lstatSync,
	mkdirSync,
	readdirSync,
	readFileSync,
	readlinkSync,
	renameSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { checkDesign, uiRevision } from "./ui.mjs";
import { saveReview, writeReport } from "./report.mjs";
import { recordFeedback } from "./feedback.mjs";
import { completionIssue, acceptanceIssue, roadmapDigest, fullCheckLabel, readRoadmap, saveRoadmap, showRoadmap, transition } from "./roadmap.mjs";
import { stringify } from "yaml";
import { checkSkills, parseScopes, showSkills } from "./skills.mjs";
import { checkRoles } from "./roles.mjs";
import { checkAssignments, showRoles, validateRoles } from "./role-plan.mjs";

import { attempt, ensure, route, routes, stageGuide, roleGuide, taskStages, compactSolo, roleFor, currentCrew, loadTask, agentId, modeOf, sessionKey, contextKey } from "./tasks.mjs";

// New generated projects need a stable candidate even before git init.
function projectFiles() {
	const skip = new Set([".git", ".work", "node_modules", "dist", "target", "test-results",
		"playwright-report", "coverage", "graphify-out", ".DS_Store"]);
	const files = [];
	function visit(prefix) {
		for (const entry of readdirSync(prefix || ".", { withFileTypes: true })) {
			const name = entry.name;
			if (skip.has(name) || name === ".env" || (name.startsWith(".env.") && name !== ".env.example")) continue;
			if (entry.isDirectory()) visit(prefix + name + "/");
			else if (entry.isFile() || entry.isSymbolicLink()) files.push(prefix + name);
		}
	}
	visit("");
	return files;
}

function inDirectory(cwd, action) {
	const previous = process.cwd();
	process.chdir(cwd);
	try { return action(); }
	finally { process.chdir(previous); }
}

function revision(cwd, omitRoadmap = false) {
	if (cwd) return inDirectory(cwd, () => revision(undefined, omitRoadmap));
	const git = (...args) => {
		const result = spawnSync("git", args, { encoding: "utf8", maxBuffer: 64 * 1024 ** 2 });
		if (args[0] === "diff") ensure(result.status === 0, "Cannot read the staged candidate");
		return result.stdout?.trim();
	};
	const sha = git("rev-parse", "--verify", "HEAD") || "uncommitted";
	// HEAD alone misses staged, unstaged and new files on a working candidate.
	const listing = spawnSync(
		"git",
		["ls-files", "--modified", "--others", "--exclude-standard", "-z"],
		{ encoding: "utf8", maxBuffer: 64 * 1024 ** 2 },
	);
	ensure(listing.status === 0 || sha === "uncommitted", "Cannot list the Git candidate");
	const hasGit = listing.status === 0;
	const staged = hasGit ? git(
		"diff",
		"--cached",
		"--raw",
		"--no-abbrev",
		"--no-renames",
	) : "";
	const paths = hasGit ? listing.stdout.split("\0").filter(Boolean) : projectFiles();
	const files = omitRoadmap ? paths.filter(path => path !== "ROADMAP.md") : paths;
	if (!files.length && !staged) return sha;
	const hash = createHash("sha256").update(staged ?? "");
	for (const file of files.sort()) {
		const stat = lstatSync(file, { throwIfNoEntry: false });
		hash.update(JSON.stringify([file, stat?.mode, stat?.size]));
		if (stat?.isFile()) hash.update(readFileSync(file));
		if (stat?.isSymbolicLink()) hash.update(readlinkSync(file));
	}
	return `${sha}+dirty.${hash.digest("hex")}`;
}

function showNext(state) {
	if (state.mode === "solo" && !state.roles?.length) {
		if (state.status === "blocked")
			console.log(`solo · resolve the blocker, then use pnpm workflow resume ${state.change} "Resolution"`);
		else if (currentCrew(state).get("lead")?.action === "work")
			console.log("solo · finish or cancel the open lead assignment before advancing");
		else {
			const command = state.stage === "verify" ? "verify" : "pass";
			console.log(`solo · after this stage use pnpm workflow ${command} ${state.change} "Result" · no assignments`);
		}
	} else {
		showPlan(state);
		showRoles(state);
	}
	showSkills(state.stage, state.scope);
}

function showPlan(state) {
	const role = roleFor(state.stage);
	const label = resolveExtensions().roles[role] ? role : "broccoli_" + role;
	if (state.mode !== "auto") {
		const plan = state.mode === "solo" ? "lead only"
			: role === "lead" ? "lead" : `start subagent ${label}`;
		console.log(`${state.mode} · ${role} · ${plan}`);
		return;
	}
	const size = state.size ?? "medium";
	const accepted = new Set(state.history
		.filter(e => e.action === "finish" && e.agent && e.agent !== "lead")
		.map(e => e.agent));
	const goal = size === "large" ? 2 : size === "medium" ? 1 : 0;
	const next = role === "lead" ? "plan the next independent assignment"
		: `delegate to ${label}`;
	const guide = size === "small" ? "lead handles focused work"
		: size === "large" ? "split work and reserve independent verification"
		: "delegate a substantive task early";
	console.log(`auto · ${size} · ${role} · ${guide}`);
	if (goal > accepted.size) {
		console.log(`Auto · ${accepted.size}/${goal} specialist results recorded · ${next}. Record why if unavailable.`);
	}
}

function saveCheck(file, state) {
	const temp = file + "." + process.pid;
	writeFileSync(temp, stringify(state), { flag: "wx", mode: 0o600 });
	renameSync(temp, file);
}

function run([action, id, ...args], ticket, batch) {
	if (action === "migrate" || action === "debt") {
		ensure(id === undefined, "workflow " + action);
		if (action === "migrate") captureLegacy(process.cwd());
		return console.log(JSON.stringify(legacyDebt(), null, 2));
	}
	if (action === "cleanup" && !id) return sweepTrees();
	if (action === "check") {
		const ext = resolveExtensions();
		validateChecks(process.cwd());
		for (const [id, variant] of Object.entries(ext.workflows)) console.log(id, variant.stages.join(" → "));
		console.log("ROADMAP.md", readRoadmap({ strict: true }).items.size);
		for (const name of routes) console.log(name, route(name).join(" → "));
		console.log("Stack skills:", checkSkills());
		console.log("Roles and links:", checkRoles());
		return;
	}
	if (action === "roles") {
		ensure(args.length <= 1, "workflow roles STAGE [SCOPE,...]");
		return showRoles({ stage: id, scope: args.length ? parseScopes(args[0]) : [] });
	}
	if (action === "skills") {
		ensure(args.length === 1, "workflow skills STAGE SCOPE[,SCOPE]");
		return showSkills(id, parseScopes(args[0]));
	}
	ensure(
		id && /^[a-z][a-z0-9-]{0,62}$/.test(id),
		"Expected a task slug. See .agents/CONTEXT.md",
	);
	const file = `.work/${id}.yaml`;
	const start = action === "start";
	if (start) ensure(!existsSync(file), "Task already exists");
	const state = start
		? { version: 1, acceptanceVersion: 1, change: id, route: args.shift(), history: [] }
		: loadTask(id);
	let isolate = true;
	const options = start && state.route === "adaptive" ? {} : null;
	while (start && args.length > 1) {
		const [flag, value] = args.splice(1, 2);
		if (options && ["--files", "--workflow", "--route", "--model", "--models", "--planning-model", "--effort", "--source", "--reason", "--max-agents"].includes(flag)) {
			const key = { "--max-agents": "maxAgents", "--planning-model": "planningModel" }[flag] ?? flag.slice(2);
			ensure(value && !Object.hasOwn(options, key), "Invalid or duplicate " + flag);
			options[key] = key === "files" ? value.split(",") : value;
			continue;
		}
		if (flag === "--worktree") {
			ensure(isolate && value === "off", "Expected --worktree off once");
			isolate = false;
			continue;
		}
		ensure(
			value && ["--mode", "--scope", "--roles", "--size"].includes(flag),
			"Expected --mode, --scope, --roles or --size with a value",
		);
		const key = flag.slice(2);
		ensure(!Object.hasOwn(state, key), "Duplicate option " + flag);
		if (key === "scope") state.scope = parseScopes(value);
		else if (key === "roles") state.roles = value.split(",");
		else state[key] = value;
	}
	if (options) {
		state.goal = args[0];
		if (state.mode) options.mode = state.mode;
		if (state.size) options.size = state.size;
		adapt(state, process.cwd(), options);
	}
	state.mode = modeOf(state);
	if (start && state.mode === "auto") state.size ??= "medium";
	if (state.size !== undefined)
		ensure((state.mode === "auto" && ["small", "medium", "large"].includes(state.size)) ||
			(state.mode === "solo" && state.size === "small"),
			"Use --size small, medium or large with Auto, or small with Solo");
	const stages = taskStages(state);
	if (start && state.workflow) state.workflowOwners = Object.fromEntries(stages.map(name => [name, roleFor(name)]));
	// Only a frozen pre-upgrade checkpoint can opt into this path. A new
	// attempt uses the normal back transaction, including ROADMAP repair.
	const legacy = ["resume", "reverify", "status"].includes(action) && legacyIssue(state);
	const reopen = action === "reverify";
	if (reopen) ensure(legacy && state.status === "done" && state.stage === stages.at(-1),
		"Reverify requires a delivered legacy task. Resume unfinished work instead.");
	const restart = legacy && (reopen || action === "resume");
	if (restart) {
		ensure(args.length === 1 && args[0]?.trim(), "workflow " + action + " ID Reason");
		ensure(reopen || ["active", "blocked"].includes(state.status), "Use reverify for a delivered legacy task");
		ensure(![...currentCrew(state).values()].some(job => job.action === "work"),
			"Finish or cancel outstanding assignments before resuming");
		let target = state.stage === "deliver" ? "verify" : state.stage;
		if (state.scope?.includes("ui") && stages.indexOf("design") >= 0 &&
			stages.indexOf(target) > stages.indexOf("design")) target = "design";
		action = "back";
		args.unshift(target);
		state.acceptanceVersion = 1;
		delete state.qa;
		delete state.batchIds;
		if (state.route === "research") state.legacyResearch = true;
		else {
			state.scenarios ??= [];
			if (reopen) state.legacyRecheck = true;
		}
	}
	if (action === "back" && state.status === "done" && state.workflow)
		ensure(resolveExtensions().digest === state.extensionDigest, "Restore the workflow configuration before reopening");
	validateRoles(state, stages);
	if (start) {
		const compact = compactSolo(state, stages);
		if (!compact && state.mode === "solo") delete state.size;
		state.stage = compact ? "implement" : stages[0];
		if (state.route !== "research") state.scenarios = [];
	}
	const stage = state.stage;
	const index = stages.indexOf(stage);
	ensure(
		state.version === 1 && state.change === id && index >= 0,
		"Check the checkpoint and route version",
	);
	if (action === "report") {
		ensure(!args.length, "workflow report ID");
		return writeReport(state);
	}
	if (action === "cleanup" || action === "merge") {
		ensure(!args.length, "workflow " + action + " ID");
		return cleanupTree(state, action === "merge", (cwd, sha) => {
			const actor = {};
			const accepted = state.history.findLast(event => event.action === "verify");
			const exceptions = accepted?.revision === sha ? accepted.scenarios?.filter(row => row.status === "manual") : [];
			const check = verifyTask({ state, cwd, sha, revision, inDirectory, actor, force: true, exceptions });
			const passed = check.kind === "passed";
			if (!passed) recordFailure(state, actor, sha, inDirectory(cwd, () => expectationDigest(projectFiles())), check.detail);
			state.history.push({ at: new Date().toISOString(), stage, action: "integration", ...actor,
				revision: sha, status: passed ? "active" : "blocked", result: "Integration CI " + check.kind });
			if (!passed) {
				const movement = transition(state, "back", stage);
				if (movement) saveRoadmap(movement);
				state.status = "blocked";
				state.stage = "verify";
				state.next = "Resolve failed integration and retry full verification";
			}
			saveCheck(file, state);
			writeReport(state);
			return passed;
		});
	}
	const details = new Map();
	const closed = state.status === "done";
	const missingTree = state.worktree && !existsSync(".work/trees/" + id);
	const replaceTree = (action === "back" && missingTree) || (reopen && !state.worktree);
	const cwd = closed || replaceTree || (legacy && missingTree) ? process.cwd() : taskDirectory(state, action === "handoff");
	if (!closed && state.workflow && !start) ensure(resolveExtensions(cwd).digest === state.extensionDigest,
		"Task tree extension inputs differ from the selected workflow");
	let sha = closed ? state.revision : revision(cwd);
	if (process.env.BROCCOLI_EXPECT) {
		ensure(process.env.BROCCOLI_EXPECT === JSON.stringify([state.history.length,sha]), "Checkpoint or candidate changed");
		delete process.env.BROCCOLI_EXPECT;
	}
	if (action === "handoff" && args.length === 1 && args[0] === "--qa")
		return console.log(JSON.stringify(qaHandoff(state, sha)));
	if (action === "observe") {
		observe(state, sha, args);
		return saveCheck(file, state);
	}
	if (action === "handoff") return console.log(JSON.stringify(handoff(state, sha, cwd, args)));
	const actor = restart ? { legacy: { reason: legacy, action: reopen ? "reverify" : "resume" } } : {};
	if (action === "event") {
		const event = clientEvent(state, sha, args);
		if (!event) return console.log("Already recorded");
		checkQueuedEvent(state, event);
		action = event.action;
		args = event.command;
		if (event.usage) actor.usage = event.usage;
		if (event.launchId) actor.launchId = event.launchId;
		Object.assign(actor, { eventId: event.eventId, eventDigest: event.eventDigest });
	}
	if (action === "status") {
		if (legacy) console.log("Legacy · " + legacy + " · workflow " + (closed ? "reverify" : "resume") + " " + id + " Reason");
		else if (closed) {
			const issue = completionIssue(state);
			ensure(!issue, issue);
			cleanupTree(state);
		}
		console.log(stringify(state));
		showRoadmap(id);
		if (state.status !== "done") {
			showNext(state);
		}
		if (
			sha !== state.revision ||
			sha.includes("dirty") ||
			sha === "uncommitted"
		)
			console.log("Compare inputs and results with current files:", sha);
		return;
	}
	ensure(state.status !== "done" || action === "back", "Route completed");
	if (action === "quick" || action === "focused") {
		ensure(!args.length && state.status === "active" && ["implement", "verify"].includes(stage),
			"Use workflow quick ID or workflow focused ID during implementation or verification");
		if (action === "quick") return quickCheck(state, cwd);
		const actor = {};
		if (state.qa?.matches.length) {
			state.qa.matches = [];
			saveCheck(file, state);
		}
		const check = verifyTask({ state, cwd, sha, revision, inDirectory, actor, preview: true });
		if (check.kind === "passed") preview(state, sha, actor.scenarios);
		else recordFailure(state, actor, sha, inDirectory(cwd, () => expectationDigest(projectFiles())), check.detail);
		saveCheck(file, state);
		ensure(check.kind === "passed", check.detail || "Focused checks " + check.kind);
		console.log("Focused checks passed in", actor.verification.durationMs, "ms");
		return;
	}
	const crew = currentCrew(state);
	const assignment = ["work", "finish", "cancel"].includes(action);
	if (assignment) {
		ensure(state.status === "active", "Task blocked");
		const agent = args.shift();
		ensure(agent && agentId.test(agent), "Invalid agent ID");
		const previous = crew.get(agent);
		if (action === "cancel" && previous?.action !== "work" &&
			args.length === 1 && args[0].trim() && withdraw(state, agent))
			return console.log("Queued request withdrawn");
		const role = action === "work" ? args.shift() : previous?.role;
		const external = stage === "verify" && role === "reviewer" &&
			(state.failedExpectations || ((state.adaptive || state.recovery) && state.roles?.includes(role)));
		ensure(state.mode !== "solo" || agent === "lead" || external, "Solo allows only lead");
		ensure(role && /^[a-z]+$/.test(role) && existsSync(roleGuide(role)), "Unknown role");
		ensure(action === "work" || previous?.action === "work", "No active assignment");
		if (actor.eventId && action === "work") ensure(previous?.action !== "work", "Assignment already active");
		ensure(previous?.action !== "work" || role === previous.role, "Finish the current assignment first");
		Object.assign(actor, { agent, role });
	}
	let force = action === "verify" && args.length > 1 && args.at(-1) === "--full";
	if (force) args.pop();
	const manual = [];
	while (action === "verify" && args.length >= 3 && args.at(-2) === "--manual")
		manual.unshift(args.splice(-2)[1]);
	if (action === "verify" && state.stage === "verify") {
		const reason = args.at(-2) === "--expectation-change" ? args.splice(-2)[1] : undefined;
		if (state.failedExpectations) {
			const digest = inDirectory(cwd, () => expectationDigest(projectFiles()));
			const change = reviewExpectations(state, sha, digest, reason);
			if (change) {
				actor.expectationChange = change;
				force = true;
			}
		}
	}
	if (action === "pass" || action === "verify") {
		if (state.adaptive) ensure(!adapt(state, cwd),
			"Risk or scope grew. Run workflow replan " + id + " with a reason");
		const ds = inDirectory(cwd, () => checkDesign(state, args, actor, sha));
		if (ds) actor.ds = ds;
	}
	const target = action === "back" ? args.shift() : null;
	if (action === "back" && args.length === 3) actor.recovery = recover(state, sha, target, args);
	let planningModel;
	if (action === "replan" && args.length === 3 && args[1] === "--planning-model")
		planningModel = args.splice(1, 2)[1];
	const note = args[0]?.trim();
	ensure(
		args.length === 1 && note,
		"Pass the goal, evidence or reason and next action as one argument",
	);
	if (action === "work" && !admit(state, actor, note, sha, revision, ticket))
		return console.log("Already recorded");
	let status = "active";
	let verification;
	let result = note;
	if (["pass", "verify", "reclassify", "replan"].includes(action) || actor.recovery) {
		ensure(
			state.status === "active" || actor.recovery,
			"Resolve the blocker first and run resume",
		);
		ensure(
			![...crew.values()].some((job) => job.action === "work"),
			"Close all assignments, including lead, using finish or cancel",
		);
	}
	switch (action) {
		case "work":
		case "finish":
		case "cancel":
			break;
		case "start":
			state.goal = note;
			break;
		case "block":
			status = "blocked";
			break;
		case "resume":
			ensure(state.status === "blocked", "Task is not blocked");
			break;
		case "back":
			ensure(
				stages.includes(target) && stages.indexOf(target) <= index,
				"Return only to the current or an earlier stage",
			);
			if (state.mode === "solo" && stages.indexOf(target) < stages.indexOf("implement"))
				delete state.size;
			state.stage = target;
			break;
		case "replan": {
			ensure(state.adaptive, "Only adaptive starts support replan");
			const inputs = planningModel === undefined
				? state.adaptive.inputs : { ...state.adaptive.inputs, planningModel };
			const grew = adapt(state, cwd, inputs);
			validateRoles(state, taskStages(state));
			if (grew) state.stage = stages[0];
			else if (stage === "deliver") state.stage = "verify";
			actor.gates = [...state.adaptive.gates];
			break;
		}
		case "reclassify": {
			ensure(
				state.route === "bugfix" && stage !== "deliver",
				"You can only reclassify a bugfix before deliver",
			);
			actor.fromRoute = state.route;
			actor.toRoute = "feature";
			state.route = actor.toRoute;
			if (state.adaptive?.effective) state.adaptive.effective.route = state.route;
			if (state.mode === "solo") delete state.size;
			delete state.workflow;
			delete state.extensionDigest;
			if (state.adaptive) delete state.adaptive.inputs.workflow;
			const nextStages = route(state.route);
			validateRoles(state, nextStages);
			state.stage = nextStages[0];
			break;
		}
		case "pass":
		case "verify": {
			ensure(
				(stage === "verify") === (action === "verify"),
				"For verify use workflow verify, for other stages use pass",
			);
			if (state.recovery && stage === "verify") {
				ensure(force, "Recovery requires workflow verify ID Evidence --full");
				ensure(!state.history.some(event => event.recovery?.kind === "defect" && event.revision === sha),
					"Fix the verified defect before verification");
			}
			checkAssignments(state, sha);
			if (state.scenarios && ["requirements", "design", "implement"].includes(stage)) {
				const names = readScenarios(cwd, id, details);
				const approval = state.route === "feature" ? "requirements" : "design";
				ensure(stage === approval || !state.scenarios.length ||
					JSON.stringify(names) === JSON.stringify(state.scenarios),
					"Scenario titles changed. Return to " + approval + " with workflow back");
				state.scenarios = names;
			}
			const graph = approveDocuments(cwd,state);
			if (graph) actor.graph = graph;
			if (action === "verify") {
				if (actor.screenshots) saveReview(id, cwd, actor);
				if (batch) {
					ensure(!state.worktree && batch.revision === sha, "Batch candidate changed");
					state.batchIds = batch.ids;
					actor.batch = { key: batch.key, content: revision(cwd, true), roadmap: roadmapDigest() };
				} else delete state.batchIds;
				const check = verifyTask({ state, cwd, sha, revision, inDirectory, actor, force, manual, batch });
				if (state.recovery && check.kind === "passed")
					ensure(check.isolated && actor.verification.level === "full", "Recovery requires isolated full CI");
				if (check.kind !== "passed")
					recordFailure(state, actor, sha, inDirectory(cwd, () => expectationDigest(projectFiles())), check.detail);
				else delete state.failedExpectations;
				verification = "verify." + check.kind;
				const label = actor.verification.level === "full" ? fullCheckLabel() : "Focused checks";
				result = check.kind === "preflight" ? "Preflight failed — " + note :
					label + " (" + (check.status ?? check.kind) + ") — " + note;
				if (check.detail) result += ". " + check.detail;
				if (check.kind !== "passed") {
					status = "blocked";
					process.exitCode = 1;
					result +=
						". Check the revision, fix the issue and retry.";
					break;
				}
			}
			if (stage === "verify" || stage === "findings")
				actor.evidenceGraph = evidenceGraph(cwd,state,actor,sha);
			if (stage === "deliver") {
				if (state.recovery) {
					const accepted = state.history[attempt(state)];
					ensure(accepted.action === "verify" && accepted.status === "active" &&
						accepted.isolated && accepted.verification?.level === "full",
						"Return to verify for fresh independent review and isolated full CI");
				}
				const verified = state.history.findLast(item => item.action === "verify");
				if (verified?.revision !== sha && verified?.batch && peerDelivery(state, verified, revision(cwd, true)))
					sha = verified.revision;
				ensure(verified?.revision === sha, "Candidate changed. Return to verify using back");
				if (!verified.application && applicationRequired({ state, cwd, plan: planFor(state, cwd) }))
					throw Error("Missing application evidence. Return to verify using back");
				const issue = acceptanceIssue(state, sha, false);
				ensure(!issue, issue);
				// Reports are ignored by Git. Restore the accepted graph before final handoff.
				const graph = evidenceGraph(cwd,state,verified,sha);
				ensure(!verified.evidenceGraph || verified.evidenceGraph.digest === graph.digest,
					"Evidence graph changed. Return to verify using back");
				verified.evidenceGraph = graph;
			}
			if (stages[index + 1]) state.stage = stages[index + 1];
			else status = "done";
			break;
		}
		default:
			throw new Error("See commands in .agents/CONTEXT.md");
	}
	const movement = transition(state, action, stage);
	if (movement && stage === "deliver" && action === "pass" && state.batchIds) {
		const { batch } = state.history.findLast(e => e.action === "verify");
		actor.batchMove = { key: batch.key, before: roadmapDigest(movement.text), after: roadmapDigest(movement.output) };
	}
	if (process.env.CODEX_THREAD_ID) {
		state.session = sessionKey(process.env.CODEX_THREAD_ID);
		if (assignment) actor.context = contextKey(id, state.session);
	}
	mkdirSync(".work", { recursive: true });
	const tmp = `${file}.${process.pid}`;
	let rollback;
	try {
		if (start || closed || restart || replaceTree) {
			if (start) state.adoptionBaseline = readAdoption(process.cwd());
			if (start) sweepTrees();
			if (start ? isolate : replaceTree || missingTree) rollback = createTree(state);
			if (restart && state.worktree && !rollback)
				console.log("Preserved task tree. Check for unmerged harness upgrades before verification.");
			const directory = taskDirectory(state);
			if (start && state.adoptionBaseline)
				preserveChecks(state.adoptionBaseline, readAdoption(directory));
			if ((start || restart) && state.workflow) ensure(resolveExtensions(directory).digest === state.extensionDigest,
				"Commit workflow extensions before starting an isolated task");
			if (start && compactSolo(state, stages)) state.scenarios = readScenarios(directory, id, details);
			if (start && !state.scope?.includes("ui")) state.uiBaseline = inDirectory(directory, uiRevision);
			sha = revision(directory);
			if (start || rollback) {
				state.verificationBase = sha.split("+")[0];
				if (state.adaptive) state.inheritedPaths = inheritedPaths(directory, state.verificationBase);
				if (sha.includes("+dirty.") && state.route !== "research")
					state.implementationBaseline = implementationBaseline(directory, state.verificationBase);
				else delete state.implementationBaseline;
			}
		}
		if (state.route !== "research" && state.stage === "implement" && (start || action === "pass")) {
			state.verificationPlan = implementationPlan(state, start ? taskDirectory(state, true) : cwd, details);
		} else if (action === "pass" && stage === "implement" && state.verificationPlan && state.scenarios?.length) {
			// A compact task can acquire its first proposal during implementation.
			if (state.verificationPlan.criteria?.[0]?.check === "Project checks")
				state.verificationPlan.criteria = implementationPlan(state, cwd, details).criteria;
		}
		if (["back", "block", "reclassify", "replan"].includes(action)) delete state.focused;
		state.status = status;
		if (status === "done") delete state.legacyRecheck;
		if (!assignment) state.revision = sha;
		state.next =
			status === "done"
				? "—"
				: status === "blocked"
					? result
					: stageGuide(state.stage);
		// Carry an implementation preview only across the immediate verification entry.
		if (action === "pass" && stage === "implement" && state.stage === "verify" &&
			state.qa?.revision === sha && state.qa.attempt === attempt(state))
			state.qa.attempt = state.history.length;
		state.history.push({
			at: new Date().toISOString(),
			stage,
			action,
			...actor,
			status,
			revision: sha,
			result,
		});
		writeFileSync(tmp, stringify(state), { flag: "wx" });
		if (movement) saveRoadmap(movement);
		renameSync(tmp, file);
	} catch (error) {
		rmSync(tmp, { force: true });
		try { rollback?.(); }
		catch (failure) { console.warn("Check task worktree before retrying.", failure.message); }
		throw error;
	}
	recordFeedback(state, verification);
	if (verification || status === "done" || action === "back") {
		try {
			writeReport(state);
		} catch {
			console.warn("Checkpoint saved. Retry with pnpm workflow report " + id);
		}
	}
	console.log(file, state.status, state.stage, state.next);
	if (start || movement || ["findings", "deliver"].includes(state.stage)) showRoadmap(id);
	if (status === "done" && state.worktree) {
		try { cleanupTree(state); }
		catch (error) { console.warn("Task complete. Retry workflow cleanup " + id, error.message); }
	}
	if (status === "active") {
		showNext(state);
	}
}
try {
	const args = process.argv.slice(2);
	if (process.env.BROCCOLI_STAGE_WORKER)
		ensure(["check","roles","skills","handoff","status"].includes(args[0]), "Stage workers cannot advance workflows");
	if (["run","card","reflect"].includes(args[0])) {
		const { runtime } = await import("./stage-runtime.mjs");
		await runtime(args);
	} else if (args[0] === "batch") {
		ensure(args.length === 2, "workflow batch JSON");
		verifyBatch(args[1], run, revision);
	} else withWriter(args, run);
} catch (error) {
	console.error(error.message);
	process.exitCode = 1;
}
