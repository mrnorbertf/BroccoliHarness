import { applicationRequired, applicationProof } from "./application-proof.mjs";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, lstatSync, readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { preflight } from "./preflight.mjs";
import { startEvidence } from "./report.mjs";
import { verificationDigest } from "./roadmap.mjs";
import { ensure } from "./tasks.mjs";
import { checkChanges, planFor } from "./verification-plan.mjs";
import { manualExceptions, matchScenarios, readScenarios } from "./scenario-evidence.mjs";
import { verifyCandidate } from "./verify-candidate.mjs";

const digest = value => createHash("sha256").update(JSON.stringify(value)).digest("hex");
const elapsed = start => Math.round(performance.now() - start);
// Template links resolve in the generated project, which validates its own docs.
const docs = files => JSON.stringify(files.filter(file =>
	file.endsWith(".md") && !file.startsWith("templates/product/")));

export function quickCheck(state, cwd) {
	const { project, files } = planFor(state, cwd);
	ensure(project !== "adopted", "Run workflow verify to execute native checks in an isolated candidate.");
	const { env, problems } = preflight({ cwd });
	ensure(!problems.length, problems.join(" "));
	const groups = [];
	if (project === "product") {
		if (files.some(path => path.startsWith("apps/web/src/"))) groups.push("web");
		if (files.some(path => path.endsWith(".rs"))) groups.push("rust");
	}
	env.BROCCOLI_QUICK_FILES = JSON.stringify(files.filter(file => existsSync(join(cwd, file))));
	env.BROCCOLI_DOC_FILES = docs(files);
	const result = spawnSync(process.execPath, [".agents/scripts/check-runner.mjs", project, "quick", ...groups],
		{ cwd, env, stdio: "inherit" });
	ensure(result.status === 0, "Quick checks failed");
}

function evidenceDigest(id, name) {
	if (!/^run-[a-zA-Z0-9_-]+$/.test(name)) return;
	const dir = resolve(".work/reports", id, name);
	try {
		if (!lstatSync(dir).isDirectory()) return;
		const hash = createHash("sha256");
		for (const file of readdirSync(dir).sort()) {
			const path = join(dir, file);
			if (!lstatSync(path).isFile()) return;
			hash.update(JSON.stringify(file)).update(readFileSync(path));
		}
		return hash.digest("hex");
	} catch { return undefined; }
}

function validCache(id, previous, key) {
	if (previous?.key !== key) return false;
	const { checksum, ...record } = previous;
	return checksum === digest(record) && Array.isArray(record.steps) && record.steps.length &&
		record.sources?.[record.evidence] && record.steps.every(step =>
			(step?.status === "reused" && record.sources[step.sourceEvidence]) ||
			(!record.complete && step?.status === "failed")) &&
		Object.entries(record.sources).every(([name, hash]) =>
			hash && hash === evidenceDigest(id, name));
}

export function failureContext(state, level, steps) {
	const failed = steps.filter(step => step.status === "failed").map(step => step.name);
	const base = state.verificationBase;
	const record = /^[a-f0-9]{40}(?:[a-f0-9]{24})?$/.test(base) && state.history?.findLast(event =>
		["verify", "integration"].includes(event.action) && event.revision === base &&
		event.isolated && event.verification?.level === level);
	const overlap = record?.verification?.steps?.filter(step =>
		step.status === "failed" && failed.includes(step.name));
	if (overlap?.length)
		return "Same check failed on the isolated base (" + overlap.map(step => step.name).join(", ") +
			"). Compare failure logs before attributing the cause";
	return "Base failure unconfirmed. Compare the failing check on a clean task base before changing unrelated files";
}

export function verifyTask({ state, cwd, sha, revision, inDirectory, actor, force, preview, manual = [], exceptions, batch }) {
	const start = performance.now();
	const plan = planFor(state, cwd, force);
	const live = applicationRequired({ state, cwd, plan });
	const addBrowser = live && plan.level === "focused" && !plan.groups.includes("browser");
	if (addBrowser) plan.groups.push("browser");
	// Preview may precede the implementation pass. Read the same delta on both paths.
	if (state.scenarios) {
		const titles = readScenarios(cwd, state.change);
		ensure(!state.scenarios.length || JSON.stringify(titles) === JSON.stringify(state.scenarios),
			"Scenario titles changed. Return to requirements or design with workflow back");
		if (titles.length) plan.scenarios = titles;
	}
	ensure(!manual.length || plan.scenarios, "No scenario needs a manual observation");
	const observations = exceptions ?? manualExceptions(manual, plan.scenarios ?? []);
	const { level, reason, files } = plan;
	if (!preview && Array.isArray(state.verificationPlan?.groups)) {
		actor.checkChanges = checkChanges(state.verificationPlan, plan);
		if (addBrowser) actor.checkChanges.reason += " · Browser required for application proof";
	}
	console.log("Verification:", level, "·", reason);
	if (plan.missingImplementation) {
		delete state.focused;
		const detail = "Missing implementation for " + state.scope.join(", ") +
			". No new implementation changes since task start. Return to implement and check the task worktree";
		actor.verification = { level, reason: detail, durationMs: elapsed(start),
			steps: [{ name: "Scope check", durationMs: elapsed(start), status: "failed" }] };
		return { kind: "failed", detail };
	}
	ensure(!preview || level === "focused", "Full CI required. Use workflow verify at verification.");
	const steps = [];
	actor.roadmapDigest = verificationDigest(state);
	const { env, problems, versions } = preflight({ cwd });
	steps.push({ name: "Preflight", durationMs: elapsed(start), status: problems.length ? "failed" : "passed" });
	// pnpm includes the workflow verb and evidence text in this variable.
	delete env.npm_lifecycle_script;
	delete env.BROCCOLI_SCENARIO_ID;
	delete env.BROCCOLI_EVIDENCE_DIR;
	delete env.BROCCOLI_CANDIDATE;
	if (batch || plan.scenarios) env.BROCCOLI_SCENARIO_ID = batch ? batch.ids.join(",") : state.change;
	if (live || batch) env.BROCCOLI_CANDIDATE = sha;
	const previous = state.focused;
	delete state.focused;
	let check, sourceDurationMs;
	// Persist a digest only. A different toolchain, environment, task or file invalidates the result.
	const key = digest([state.change, cwd, sha, plan, state.verificationBase,
		state.adaptive && [state.mode, state.scope, state.roles, state.adaptive.risk, state.adaptive.gates],
		actor.roadmapDigest, versions, process.platform, process.arch,
		Object.keys(env).sort().map(name => [name, env[name]])]);
	delete env.BROCCOLI_FAILED_CHECKS;
	const cached = !live && level === "focused" && validCache(state.change, previous, key);
	if (problems.length) {
		check = { kind: "preflight", detail: problems.join(" ") };
	} else if (cached && previous.complete) {
		actor.evidence = previous.evidence;
		sourceDurationMs = previous.durationMs;
		steps.push(...previous.steps);
		check = { kind: "passed", isolated: true, status: 0 };
		console.log("Reused", previous.steps.length, "successful steps");
	} else {
		env.BROCCOLI_DOC_FILES = docs(files);
		const contract = batch && digest([cwd, sha, state.verificationBase, plan.project, versions, env]);
		const shared = batch?.runs.get(contract);
		if (shared) {
			ensure(shared.hash && evidenceDigest(shared.id, shared.evidence) === shared.hash, "Shared evidence changed");
			actor.sharedFrom = shared.id;
			env.BROCCOLI_EVIDENCE_DIR = shared.path;
			steps.push(...structuredClone(shared.steps));
			check = { ...shared.check };
		} else {
			const evidence = startEvidence(state.change);
			if (evidence) {
				actor.evidence = evidence.name;
				env.BROCCOLI_EVIDENCE_DIR = evidence.path;
			}
			const retry = cached ? previous.steps : [];
			const last = level === "full" && state.history?.findLast(event =>
				["verify", "integration"].includes(event.action));
			const priority = last?.isolated && last.verification?.level === "full" && last.status === "blocked" &&
				Array.isArray(last.verification.steps)
				? last.verification.steps : retry;
			env.BROCCOLI_FAILED_CHECKS = priority.filter(step => step?.status === "failed" && typeof step.name === "string").map(step => step.name).join(",");
			const reuse = retry.filter(step => step.status === "reused" && step.name !== "Frozen install");
			check = inDirectory(cwd, () => verifyCandidate({ env, revision, sha, plan, steps, reuse, state, versions }));
			if (batch && evidence && check.kind === "passed" && revision(cwd) === sha)
				batch.runs.set(contract, { id: state.change, evidence: evidence.name, path: evidence.path,
					hash: evidenceDigest(state.change, evidence.name), steps: structuredClone(steps.slice(1)), check: { ...check } });
		}
	}
	if (check.kind === "failed" && state.adaptive)
		check.detail = [check.detail, failureContext(state, level, steps)].filter(Boolean).join(". ");
	if (check.kind === "passed" && (revision(cwd) !== sha || (cached && !validCache(state.change, previous, key)) ||
		actor.roadmapDigest !== verificationDigest(state))) check.kind = "changed";
	if (plan.scenarios && check.kind === "passed") {
		const rows = matchScenarios(state.change, plan.scenarios, steps, observations);
		actor.scenarios = rows;
		const missing = rows.filter(row => row.status === "missing" || row.status === "manual");
		if (missing.length) {
			const labels = missing.map(row => "[" + state.change + "] " + (row.name ?? "<test title>"));
			check = { kind: "failed", isolated: check.isolated, detail: "Missing passing tests — " + labels.join(", ") };
		}
	}
	if (live && (check.kind === "passed" || (env.BROCCOLI_EVIDENCE_DIR &&
		existsSync(join(env.BROCCOLI_EVIDENCE_DIR, "application-proof.v1.json"))))) {
		const detail = applicationProof({ state, cwd, plan, actor, sha, evidenceDir: env.BROCCOLI_EVIDENCE_DIR });
		if (detail) check = { ...check, kind: "failed", detail: [check.detail, detail].filter(Boolean).join(". ") };
	}
	actor.isolated = check.isolated;
	actor.verification = { level, reason, durationMs: elapsed(start), sourceDurationMs, steps };
	const complete = check.kind === "passed";
	if (level === "focused" && check.isolated && ((preview && complete) ||
		(check.kind === "failed" && steps.some(step => step.status === "failed") &&
			revision(cwd) === sha && actor.roadmapDigest === verificationDigest(state)))) {
		const captures = evidenceDigest(state.change, actor.evidence);
		if (captures && (!cached || validCache(state.change, previous, key))) {
			const sources = { [actor.evidence]: captures };
			const results = steps.slice(1).map(step => {
				if (step.status === "failed") return step;
				const sourceEvidence = step.sourceEvidence ?? actor.evidence;
				if (step.sourceEvidence) sources[sourceEvidence] = previous.sources[sourceEvidence];
				return { ...step, status: "reused", sourceEvidence };
			});
			const record = { key, complete, sources, evidence: actor.evidence,
				durationMs: sourceDurationMs ?? actor.verification.durationMs, steps: results };
			state.focused = { ...record, checksum: digest(record) };
		}
	}
	return check;
}
