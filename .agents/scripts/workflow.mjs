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
import { startEvidence, writeReport } from "./report.mjs";
import { recordFeedback } from "./feedback.mjs";
import { readRoadmap, roadmapDigest, saveRoadmap, showRoadmap, transition } from "./roadmap.mjs";
import { stringify } from "yaml";
import { checkSkills, parseScopes, showSkills } from "./skills.mjs";
import { checkRoles } from "./roles.mjs";
import { checkAssignments, showRoles, validateRoles } from "./role-plan.mjs";

import { ensure, route, routes, roleFor, currentCrew, loadTask, agentId, modeOf, sessionKey } from "./tasks.mjs";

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

function revision() {
	const git = (...args) =>
		spawnSync("git", args, { encoding: "utf8" }).stdout?.trim();
	const sha = git("rev-parse", "--verify", "HEAD") || "uncommitted";
	// HEAD alone misses staged, unstaged and new files on a working candidate.
	const listing = spawnSync(
		"git",
		["ls-files", "--modified", "--others", "--exclude-standard", "-z"],
		{ encoding: "utf8" },
	);
	const hasGit = listing.status === 0;
	const staged = hasGit ? git(
		"diff",
		"--cached",
		"--raw",
		"--no-abbrev",
		"--no-renames",
	) : "";
	const files = hasGit ? listing.stdout.split("\0").filter(Boolean) : projectFiles();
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

function run([action, id, ...args]) {
	if (action === "check") {
		console.log("ROADMAP.md", readRoadmap().items.size);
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
		? { version: 1, change: id, route: args.shift(), history: [] }
		: loadTask(id);
	while (start && args.length > 1) {
		const [flag, value] = args.splice(1, 2);
		ensure(
			value && ["--mode", "--scope", "--roles"].includes(flag),
			"Expected --mode, --scope or --roles with a value",
		);
		const key = flag.slice(2);
		ensure(!Object.hasOwn(state, key), "Duplicate option " + flag);
		if (key === "scope") state.scope = parseScopes(value);
		else if (key === "roles") state.roles = value.split(",");
		else state.mode = value;
	}
	state.mode = modeOf(state);
	const stages = route(state.route);
	validateRoles(state, stages);
	if (start) state.stage = stages[0];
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
	const sha = revision();
	if (action === "status") {
		console.log(stringify(state));
		showRoadmap(id);
		if (state.status !== "done") {
			showRoles(state);
			showSkills(stage, state.scope);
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
	const crew = currentCrew(state);
	const assignment = ["work", "finish", "cancel"].includes(action);
	const actor = {};
	if (assignment) {
		ensure(state.status === "active", "Task blocked");
		const agent = args.shift();
		ensure(agent && agentId.test(agent), "Invalid agent ID");
		ensure(state.mode !== "solo" || agent === "lead", "Solo allows only lead");
		const previous = crew.get(agent);
		const role = action === "work" ? args.shift() : previous?.role;
		ensure(role && /^[a-z]+$/.test(role) && existsSync(`.codex/agents/${role}.toml`), "Unknown role");
		ensure(action === "work" || previous?.action === "work", "No active assignment");
		ensure(previous?.action !== "work" || role === previous.role, "Finish the current assignment first");
		Object.assign(actor, { agent, role });
	}
	if (action === "pass" || action === "verify") {
		const ds = checkDesign(state, args);
		if (ds) actor.ds = ds;
	}
	const target = action === "back" ? args.shift() : null;
	const note = args[0]?.trim();
	ensure(
		args.length === 1 && note,
		"Pass the goal, evidence or reason and next action as one argument",
	);
	let status = "active";
	let verification;
	let result = note;
	if (["pass", "verify", "reclassify"].includes(action)) {
		ensure(
			state.status === "active",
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
			if (!state.scope?.includes("ui")) state.uiBaseline = uiRevision();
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
			state.stage = target;
			break;
		case "reclassify": {
			ensure(
				state.route === "bugfix" && stage !== "deliver",
				"You can only reclassify a bugfix before deliver",
			);
			actor.fromRoute = state.route;
			actor.toRoute = "feature";
			state.route = actor.toRoute;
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
			checkAssignments(state, sha);
			if (action === "verify") {
				actor.roadmapDigest = roadmapDigest();
				const evidence = startEvidence(id);
				if (evidence) actor.evidence = evidence.name;
				const check = spawnSync("pnpm", ["check:ci"], {
					stdio: "inherit",
					env: { ...process.env, BROCCOLI_EVIDENCE_DIR: evidence?.path },
				});
				verification = check.status === 0 ? "verify.passed" : "verify.failed";
				result =
					"pnpm check:ci (" +
					(check.status ?? check.error?.message ?? check.signal) +
					") — " +
					note;
				if (check.status !== 0 || revision() !== sha || actor.roadmapDigest !== roadmapDigest()) {
					if (check.status === 0) verification = "verify.changed";
					status = "blocked";
					process.exitCode = 1;
					result +=
						". Check the revision, fix the issue and retry.";
					break;
				}
			}
			if (stage === "deliver") {
				ensure(
					state.history.findLast((item) => item.action === "verify")
						?.revision === sha,
					"Candidate changed. Return to verify using back",
				);
			}
			if (stages[index + 1]) state.stage = stages[index + 1];
			else status = "done";
			break;
		}
		default:
			throw new Error("See commands in .agents/CONTEXT.md");
	}
	const movement = transition(state, action, stage);
	if (process.env.CODEX_THREAD_ID)
		state.session = sessionKey(process.env.CODEX_THREAD_ID);
	state.status = status;
	if (!assignment) state.revision = sha;
	state.next =
		status === "done"
			? "—"
			: status === "blocked"
				? result
				: `.agents/stages/${state.stage}/CONTEXT.md`;
	state.history.push({
		at: new Date().toISOString(),
		stage,
		action,
		...actor,
		status,
		revision: sha,
		result,
	});
	mkdirSync(".work", { recursive: true });
	const tmp = `${file}.${process.pid}`;
	writeFileSync(tmp, stringify(state), { flag: "wx" });
	try {
		if (movement) saveRoadmap(movement);
		renameSync(tmp, file);
	} catch (error) {
		rmSync(tmp, { force: true });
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
	if (status === "active") {
		const role = roleFor(state.stage);
		const plan = state.mode === "solo" ? "lead only"
			: state.mode === "auto" ? "lead delegates independent work as needed"
			: role === "lead" ? "lead" : `start subagent broccoli_${role}`;
		console.log(`${state.mode} · ${role} · ${plan}`);
		showRoles(state);
		showSkills(state.stage, state.scope);
	}
}
try {
	run(process.argv.slice(2));
} catch (error) {
	console.error(error.message);
	process.exitCode = 1;
}
