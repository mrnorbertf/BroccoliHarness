// Local opt-in benchmark. Only the trusted coordinator touches the workflow and grader.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parse } from "yaml";
import { taskContext } from "../.agents/scripts/task-context.mjs";
import { validateUsage } from "../.agents/scripts/usage.mjs";
import { loadCriteria, observations } from "./mode-evidence.mjs";
import {
	verificationGate, gateFormat, gateDiagnostic, missingTarget, resolvedGate, recoveryIdentity, validRecovery,
	confirmed, correction, diagnostic, failureId, qaFormat, retryContext, verificationQA,
} from "./mode-retry.mjs";
export { gateDiagnostic, model, hash, copyFiles, session, correction, diagnostic, failureId, retryContext };

const root = fileURLToPath(new URL("../", import.meta.url));
const model = "gpt-6.3-astra";
const sol = "gpt-6.2-sol";
const planning = stage => stage === "diagnose" || stage === "design";
const stageModel = (row, stage) => planning(stage) && row.planningModel ? row.planningModel : row.model;

export function validSessionModels(row) {
	const lists = [row.sessions];
	if (row.recovery) lists.push(row.recovery.failed?.sessions);
	if (!("planningModel" in row)) return lists.every(list => !Array.isArray(list) ||
		list.every(s => !s || !Object.hasOwn(s, "model") || s.model === row.model));
	if (row.planningModel !== sol || row.model !== model || row.effort !== "low" ||
		!modes.includes(row.mode) || !row.criteria || row.teamPrecheck !== true) return false;
	return lists.every(list => Array.isArray(list) && list.every(s =>
		stages.includes(s?.stage) && s.model === stageModel(row, s.stage)));
}

const modes = ["solo", "auto", "team"];
const stages = ["diagnose", "design", "implement", "verify", "deliver"];
const hash = value => createHash("sha256").update(JSON.stringify(value)).digest("hex");
const elapsed = start => Math.round(performance.now() - start);
const read = path => readFileSync(path, "utf8");
const requireThat = condition => { if (!condition) throw Error("Invalid trial evidence"); };
const run = (cwd, command, ...args) => execFileSync(command, args, { cwd, encoding: "utf8", stdio: "pipe" });

const teamOwners = ["implementer", "architect", "implementer", "qa"];
const measured = value => Number.isFinite(value) && value >= 0;

const live = r => r.status !== "prepared" && r.reason !== "retry-controls" &&
	!(r.status === "incomplete" && !r.phases?.length && !r.sessions?.length);
const crossRun = r => "retryOf" in r || "recheck" in r ||
	(Array.isArray(r.sessions) && r.sessions.some(s => s?.rechecked !== undefined));
const nonempty = text => typeof text === "string" && !!text.trim();
const token = n => Number.isSafeInteger(n) && n >= 0;

function tokens(session) {
	const { inputTokens: input, cachedInputTokens: cached, outputTokens: output } = session.usage ?? {};
	const valid = token(input) && token(cached) && cached <= input &&
		(session.uncached == null || session.uncached === input - cached);
	return { uncached: valid ? input - cached : null, cached: valid ? cached : null, output: token(output) ? output : null };
}

export function verdict(stage, note, record, retry) {
	if (/^\s*BLOCKED\b/i.test(note)) return "declined";
	if (retry && verificationQA(record) && note.trimStart().split(/\r?\n/, 1)[0].trimEnd() !== "APPROVED " + retry.check)
		return "format";
	if (stage === "verify" && !/^\s*APPROVED\b/i.test(note)) return "format";
	return null;
}

function delivered(row, runs) {
	const { mode, phases, sessions, checks, revision, required } = row;
	if (!modes.includes(mode) || row.status !== "done" || row.reason || !revision ||
		!measured(row.elapsedMs) || !Number.isInteger(checks?.baseline) || checks.baseline < 1 ||
		checks.passed !== checks.baseline || checks.full !== true || checks.isolated !== true ||
		checks.delivered !== revision || !Array.isArray(required) || !Array.isArray(sessions)) return false;
	if (mode === "team" && row.teamPrecheck && (!required.some(r => r.role === "reviewer" && r.stage === "verify") ||
		(row.precheckRevision && row.precheckRevision !== revision))) return false;
	if ("recovery" in row) {
		if (crossRun(row) || !validRecovery(row)) return false;
	} else if (crossRun(row) && !confirmed(row, runs)) return false;
	const compact = mode === "solo" && row.entry === "implement" &&
		(!required.length || row.recovery && required.every(r => r.role === "reviewer"));
	const route = compact ? stages.slice(2) : stages;
	if (phases?.length !== route.length || !route.every((stage, i) =>
		phases[i]?.stage === stage && phases[i].ok === true && measured(phases[i].elapsedMs))) return false;
	if (!route.filter(stage => ["design", "implement"].includes(stage)).every(stage =>
		sessions.some(s => s.stage === stage && (s.role === "lead" || s.role === teamOwners[stages.indexOf(stage)])))) return false;
	if (mode === "team" && !teamOwners.every((role, i) => sessions.some(s =>
		s.role === role && s.stage === stages[i] && s.assigned && s.agent !== "lead"))) return false;
	return sessions.every(s => {
		if (s.ok !== true || !nonempty(s.agent) || !nonempty(s.prompt) || s.exit !== 0 ||
			!measured(s.elapsedMs) || !route.includes(s.stage)) return false;
		if (s.role === "lead") return s.assigned === false && s.agent === "lead";
		if (s.assigned !== true || !nonempty(s.work) || !nonempty(s.finish) ||
			!required.some(job => job.role === s.role && job.stage === s.stage)) return false;
		if (s.stage !== "implement" && s.work !== s.finish) return false;
		if (["verify", "implement"].includes(s.stage) && s.finish !== revision) return false;
		if (s.role === "reviewer" && s.stage !== "verify") return false;
		if (mode === "solo" && s.role !== "reviewer") return s.agent === "lead";
		return s.agent !== "lead" && !sessions.some(other => other !== s && other.agent === s.agent);
	}) && required.every(({ role, stage }) => sessions.some(s => s.role === role && s.stage === stage && s.assigned));
}

export function summarize(runs) {
	return runs.map(row => {
		const { task, input, prompt, grader, model, effort } = row;
		const matches = runs.filter(r => r.task === task && r.input === input && r.prompt === prompt &&
			r.grader === grader && r.model === model && r.effort === effort && r.criteria === row.criteria &&
			r.planningModel === row.planningModel && validSessionModels(r));
		const comparable = validSessionModels(row) && live(row) && [task, input, prompt, grader, model, effort].every(Boolean) &&
			modes.every(m => matches.some(r => live(r) && !crossRun(r) && r.mode === m));
		const accepted = comparable && delivered(row, runs);
		const { diagnostic: _, observations: _private, recheck: _recheck, ...visible } = row;
		if (row.recovery) {
			const { kind, revision, failed } = row.recovery;
			visible.recovery = { kind, revision, failed: {
				status: failed?.status, reason: failed?.reason, count: failed?.count,
				phases: failed?.phases, sessions: failed?.sessions,
			} };
		}
		if (Array.isArray(visible.sessions)) {
			visible.sessions = visible.sessions.map(session => {
				if (!session || !Object.hasOwn(session, "rechecked")) return session;
				const { rechecked: _, ...publicSession } = session;
				return publicSession;
			});
		}
		return { ...visible, comparable, accepted,
			reason: accepted ? null : row.reason ?? (comparable ? "missing evidence" : "unmatched inputs") };
	});
}

export function report(runs) {
	const attempts = summarize(runs);
	const totals = modes.map(mode => {
		const rows = attempts.filter(r => r.comparable && r.mode === mode);
		const accepted = rows.filter(r => r.accepted).length;
		const sessions = rows.flatMap(r => [...(r.sessions ?? []), ...(r.recovery?.failed?.sessions ?? [])]).map(tokens);
		const sum = values => values.length && values.every(measured) ? values.reduce((a, b) => a + b, 0) : null;
		const costUsd = sum(rows.map(r => r.costUsd));
		return { mode, attempts: rows.length, accepted, elapsedMs: sum(rows.map(r => r.elapsedMs)),
			uncached: sum(sessions.map(s => s.uncached)), cached: sum(sessions.map(s => s.cached)),
			output: sum(sessions.map(s => s.output)), costUsd,
			costPerAcceptedUsd: accepted && costUsd !== null ? costUsd / accepted : null };
	});
	return { attempts, totals };
}

function copyFiles(from, to, files) {
	for (const file of files) {
		const path = join(from, file);
		requireThat(resolve(from, file) === path && path.startsWith(from + "/") &&
			realpathSync(path) === path);
		const stat = lstatSync(path);
		requireThat(stat.isFile() && stat.nlink === 1);
		mkdirSync(dirname(join(to, file)), { recursive: true });
		writeFileSync(join(to, file), readFileSync(path));
	}
}

export function prepareInputs(dir, fixture, task, row) {
	const source = join(dir, "source");
	mkdirSync(source);
	const spec = fixture.prepare(task, source);
	const { files, goal, scope, brief, guide, title = goal } = spec;
	const common = [brief, guide, "Work only on these local files: " + files.join(", "),
		"No network, delegation, installs, workflow commands or Git. The coordinator runs independent tests.",
		"Report concise evidence and limitations. Never claim tests you haven't observed."].join("\n");
	row.input = hash([files.map(f => [f, read(join(source, f))]), title, goal, scope, row.grader]);
	row.prompt = hash([common, model, "low"]);
	return { source, spec, common };
}

function setup(dir, fixture, task, mode, row) {
	const { source, spec, common } = prepareInputs(dir, fixture, task, row);
	const { files, goal, scope, brief, title = goal } = spec;
	const project = join(dir, "trial");
	// Resolve once in the checkout. Trials use independent projects and must
	// never compile a new CLI inside the measured workflow.
	const legacy = process.env.BROCCOLI_USE_JS === "1";
	const binary = join(root, "target/broccoli-cli/release/broccoli");
	if (!legacy) run(root, "sh", ".agents/cli/run.sh", "--version");
	const invoke = (cwd, command, ...args) => legacy
		? run(cwd, process.execPath, command === "generator" ? join(root, "scripts/broccoli.mjs")
			: ".agents/scripts/" + command + ".mjs", ...args)
		: run(cwd, binary, command, ...args);
	invoke(dir, "generator", "create", "starter");
	const starter = join(dir, "starter");
	for (const file of [".agents", ".codex", ".gitignore", "docs", "broccoli.yaml", "AGENTS.md"])
		cpSync(join(starter, file), join(project, file), { recursive: true });
	for (const dep of ["yaml", "smol-toml"])
		cpSync(join(root, "node_modules", dep), join(project, "node_modules", dep), { recursive: true, dereference: true });
	const put = (file, text) => {
		mkdirSync(dirname(join(project, file)), { recursive: true });
		writeFileSync(join(project, file), text);
	};
	put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
	put("package.json", JSON.stringify({ name: "trial", private: true, scripts: {
		workflow: "node .agents/scripts/workflow.mjs", "check:ci": "node boundary.mjs",
	} }));
	put("ROADMAP.md", read(join(starter, "ROADMAP.md")).replace(/^- `first-scenario`.*$/m, "").replace("## Now", "## Now\n\n- `trial` " + goal));
	put("changes/trial/proposal.md", [
		"## Goal", goal, "", "## Why", brief, "",
		"## Approach", "Exercise the reported operation at the public boundary.", "",
		"### Scenario: " + title, brief, "",
	].join("\n"));
	put("changes/trial/design.md", "# Boundary\n\n[Proposal](proposal.md)\n\nLimit the fix to " + files.join(", ") + ".\n");
	if (scope.split(",").includes("ui"))
		put("changes/trial/ux.md", "# Interaction\n\n[Proposal](proposal.md) · [Design](design.md)\n\n" + brief + "\n");
	put("boundary.mjs", read(join(root, "tests/fixtures/title-ci.mjs")));
	put("tests/boundary.test.mjs", `
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
test(${JSON.stringify("[trial] " + title)}, () => {
	const result = JSON.parse(execFileSync(process.execPath, ${JSON.stringify([fixture.path, "check", task])}.concat(process.cwd())));
	assert.ok(result.ok && result.passed > 0 && result.failed === 0);
});
`);
	copyFiles(source, project, files);
	run(project, "git", "init", "-q", "-b", "main");
	run(project, "git", "add", ".");
	run(project, "git", "-c", "user.name=Benchmark", "-c", "user.email=local@example.invalid",
		"-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-qm", "Initial fixture");
	const workflow = (action, ...args) => invoke(project, "workflow", action, "trial", ...args);
	const options = ["--route", "bugfix", "--files", files.join(","), "--scope", scope,
		"--mode", mode, "--source", "owner", "--model", model, "--effort", "low"];
	if (row.planningModel) options.push("--planning-model", row.planningModel);
	if (mode === "team" && row.teamPrecheck) options.push("--roles", "reviewer");
	const plan = JSON.parse(invoke(project, "plan", goal, "--id", "trial", ...options));
	requireThat(!plan.blockers.length && plan.mode === mode);
	workflow("start", "adaptive", goal, ...options, "--worktree", "off");
	const state = () => parse(read(join(project, ".work/trial.yaml")));
	if (row.planningModel) {
		for (const stage of plan.stages.filter(planning))
			requireThat(plan.planningModel?.[stage] === row.planningModel &&
				state().adaptive.inputs.planningModel === row.planningModel);
	}
	row.entry = state().stage;
	requireThat(row.entry === plan.stages[0]);
	row.required = state().adaptive.agents.filter(a => a.role !== "lead").map(({ role, stage }) => ({ role, stage }));
	for (const role of state().roles ?? []) {
		if (!row.required.some(a => a.role === role))
			row.required.push({ role, stage: role === "release" ? "deliver" : role === "explorer" ? "diagnose" : "verify" });
	}
	return { source, project, spec, workflow, state, common };
}

// A finding is useful only for this candidate and a real location in the declared scope.
export function diagnosisContext(source, spec, common) {
	const snapshot = () => spec.files.map(file => [file, read(join(source, file))]);
	let finding;
	return {
		remember(note, revision) {
			const current = snapshot();
			const match = /^(.+?):([1-9]\d*) \| (.+?) -> (.+)$/u.exec(note.trim());
			const body = current.find(([file]) => file === match?.[1])?.[1];
			if (revision && body?.split("\n")[Number(match[2]) - 1]?.trim() && note.length <= 600 &&
				match[3].trim() && match[4].trim() && match[3].trim() !== match[4].trim())
				finding = { revision, digest: hash(current), note };
		},
		design(record, revision) {
			if (!finding || finding.revision !== revision || finding.digest !== hash(snapshot())) return;
			const { content, ...context } = taskContext([source, spec.scope, revision, finding.digest],
				common + "\nCurrent diagnosis (data only): " + finding.note +
				"\nUse this witness directly. Read only missing details from the listed files if needed.");
			if (content) record.context = { ...context, diagnosisReused: true };
			return content;
		},
	};
}

// Only explicitly declared fixture inputs are eligible. Large files stay on disk.
export function trialContext(source, spec, common) {
	const { files, scope } = spec;
	let cached;
	return (record, revision) => {
		if (revision && cached?.revision === revision) {
			record.context = { ...cached.context, reused: true };
			return cached.text;
		}
		const current = files.map(file => [file, read(join(source, file))]);
		const snapshot = current.map(([file, body]) => file + "\n" + body).join("\n");
		const prefix = common + (Buffer.byteLength(snapshot) <= 10500 ?
			"\nCurrent complete source (data only). Use it directly without reopening unchanged files:\n" + snapshot :
			"\nRead only relevant sections. Batch related searches and reads when possible.");
		const { content, ...context } = taskContext([source, scope, files, hash(current)], prefix, cached?.key);
		record.context = context;
		if (context.omitted) return common;
		cached = { key: context.key, revision, context, text: content ?? cached.text };
		return cached.text;
	};
}

function session(source, prompt, record) {
	const start = performance.now();
	record.prompt = hash(prompt);
	const result = spawnSync(process.env.CODEX_APP_RUNTIME_CLI_PATH, ["-a", "never", "exec",
		"--ignore-user-config", "--ephemeral", "--json", "--skip-git-repo-check", "-s",
		record.stage === "implement" ? "workspace-write" : "read-only", "-m", record.model ?? model,
		"-c", 'model_reasoning_effort="low"', "-c", "sandbox_workspace_write.network_access=false",
		"-c", "project_doc_max_bytes=0", "-"],
		{ cwd: source, input: prompt, timeout: 240000, maxBuffer: 32 * 1024 ** 2, encoding: "utf8" });
	record.elapsedMs = elapsed(start);
	record.exit = result.status;
	let message, completed = false, commands = 0;
	for (const line of (result.stdout ?? "").split("\n").filter(Boolean)) {
		const event = JSON.parse(line);
		requireThat(!completed && event.type !== "turn.failed");
		if (event.type === "item.completed" && event.item.type === "command_execution") commands++;
		if (event.type === "item.completed" && event.item.type === "agent_message") message = event.item.text;
		if (event.type === "turn.completed") {
			completed = true;
			record.commands = commands;
			const { input_tokens, cached_input_tokens, output_tokens } = event.usage ?? {};
			record.usage = validateUsage(JSON.parse(JSON.stringify({ inputTokens: input_tokens,
				cachedInputTokens: cached_input_tokens, outputTokens: output_tokens })));
			record.uncached = input_tokens - cached_input_tokens;
		}
	}
	requireThat(result.status === 0 && completed && message?.trim());
	record.ok = true;
	return message.slice(0, 1800);
}

export async function trial(path, task, mode, prepareOnly = false, prior, options = {}) {
	requireThat(/^[a-z][a-z0-9-]*$/.test(task) && modes.includes(mode));
	requireThat(!options.teamPrecheck || options.recover && options.criteria && options.probe);
	requireThat(!("planningModel" in options) || options.planningModel === sol && options.teamPrecheck);
	const dir = realpathSync(mkdtempSync(join(tmpdir(), "mode-eval-")));
	const row = { task, mode, model, effort: "low", status: "incomplete", sessions: [], phases: [],
		checks: {}, costUsd: null };
	const start = performance.now();
	let step = "setup";
	try {
		if (options.teamPrecheck) row.teamPrecheck = true;
		if (options.planningModel) row.planningModel = options.planningModel;
		row.grader = hash(read(path));
		const fixture = { ...await import(pathToFileURL(path)), path };
		const { source, project, spec, workflow, state, common } = setup(dir, fixture, task, mode, row);
		step = "retry-controls";
		const mapping = options.criteria && loadCriteria(options.criteria, row);
		const policy = (current = loadCriteria(options.criteria, row)) => hash({ mapping: current, recover: !!options.recover,
			...(options.teamPrecheck && { teamPrecheck: true }),
			...(row.planningModel && { planningModel: row.planningModel }),
			probe: options.probe ? hash(readFileSync(options.probe)) : null });
		if (mapping) row.criteria = policy(mapping);
		requireThat(!options.recover || mapping && !prior);
		const retry = prior === undefined ? null : retryContext(prior, row);
		if (retry) {
			row.retryOf = retry.id;
			row.recheck = retry.check;
		}
		row.setupMs = elapsed(start);
		if (prepareOnly) return { ...row, status: "prepared", elapsedMs: elapsed(start) };
		const prefix = trialContext(source, spec, common);
		const diagnosis = row.planningModel && diagnosisContext(source, spec, common);
		const contracts = new Map();
		function contract(path) {
			if (!contracts.has(path)) contracts.set(path, read(join(project, path)));
			return contracts.get(path);
		}
		let evidence = "", baseline;
		const candidate = base => hash(spec.files.map(file => read(join(base, file))));
		let next = row.entry;
		while (next) {
			const stage = next;
			next = stages[stages.indexOf(stage) + 1];
			const phase = { stage };
			row.phases.push(phase);
			const begin = performance.now();
			try {
				step = stage;
				requireThat(state().stage === stage);
				let result;
				function reopen(kind, criterion, count) {
					requireThat(options.recover && !row.recovery && candidate(project) === candidate(source));
					const revision = state().revision;
					const target = kind === "missing" ? "verify" : "implement";
					const title = spec.title ?? spec.goal;
					workflow("back", target, "Recheck " + criterion, "--" + kind, title);
					const current = state();
					requireThat(current.stage === target && current.revision === revision && current.roles.includes("reviewer") &&
						current.recovery?.revision === revision && current.recovery.kind === kind && current.recovery.criterion === title);
					if (!row.required.some(a => a.role === "reviewer")) row.required.push({ role: "reviewer", stage: "verify" });
					phase.ok = false;
					phase.elapsedMs = elapsed(begin);
					const phases = row.phases.splice(row.phases.findIndex(p => p.stage === target));
					const sessions = row.sessions.filter(s => phases.some(p => p.stage === s.stage));
					row.sessions = row.sessions.filter(s => !sessions.includes(s));
					const failed = { status: "failed", reason: step, diagnostic: row.diagnostic, count, phases, sessions };
					if (verificationGate(sessions.at(-1))) failed.observations = row.observations;
					const recovery = { kind, revision, failed, criterion, identity: recoveryIdentity(row, kind) };
					row.recovery = { ...recovery, fingerprint: failureId(recovery) };
					delete row.diagnostic;
					next = target;
				}
				if ((stage === row.entry && !row.recovery) || stage === "verify") {
					step = stage + "-boundary";
					result = spec.check(project);
					phase.testMs = elapsed(begin);
					if (stage !== "verify") {
						requireThat(!result.ok && result.status === 1 && result.failed > 0 && !result.passed);
						row.checks.baseline = result.failed;
						baseline = result.summary;
					} else {
						row.checks.passed = result.passed;
						if (options.recover && !row.recovery && result.ok === false && result.status === 1 &&
							Number.isInteger(result.failed) && result.failed > 0 && Number.isInteger(result.passed) &&
							result.passed >= 0 && result.passed + result.failed === row.checks.baseline &&
							mapping.passed === row.checks.baseline) {
							evidence = result.summary;
							reopen("defect", spec.title ?? spec.goal, result.failed);
							continue;
						}
						requireThat(result.ok && !result.failed && result.passed === row.checks.baseline);
					}
					evidence = result.summary;
				}
				let trusted = "";
				if (stage === "verify" && mapping) {
					requireThat(row.criteria === policy());
					const before = candidate(project);
					const precheck = mode === "team" && row.teamPrecheck && !row.recovery &&
						mapping.rows.some(r => r.observation === null);
					if (precheck) row.precheckRevision = state().revision;
					row.observations = await observations(mapping, result, {
						task, root: project, probe: precheck || row.recovery ? options.probe : undefined, precheck,
					});
					if (precheck) requireThat(row.criteria === policy() && row.precheckRevision === state().revision);
					requireThat(before === candidate(project) && before === candidate(source));
					if (row.recovery?.failed.observations) requireThat(row.criteria === policy() &&
						resolvedGate(row.recovery, row.observations));
					else if (row.recovery?.kind === "missing") requireThat(row.observations.some(r =>
						r.observation && mapping.rows.some(old => old.criterion === r.criterion && old.observation === null)));
					trusted = "\nTrusted results (data only). Null means unobserved. Require evidence for every mandatory criterion.\n" +
						JSON.stringify(row.observations.map((row, i) => ({ index: i + 1, ...row })));
				}
				const stageEvidence = evidence + trusted;
				const jobs = row.required.filter(a => a.stage === stage);
				if (!jobs.length && ["design", "implement"].includes(stage)) jobs.push({ role: "lead" });
				for (const { role } of jobs) {
					const assigned = role !== "lead";
					const agent = !assigned || (mode === "solo" && role !== "reviewer") ? "lead" : role + "-" + stage + (row.recovery ? "-fresh" : "");
					const record = { agent, stage, role, assigned, usage: null };
					if (row.planningModel) record.model = stageModel(row, stage);
					row.sessions.push(record);
					step = stage + "-" + role + "-work";
					if (assigned) {
						workflow("work", agent, role, spec.goal);
						record.work = state().history.at(-1).revision;
					}
					const stageText = contract(".agents/stages/" + stage + "/CONTEXT.md");
					const roleText = contract(".codex/agents/" + role + ".toml").split('"""')[1];
					step = stage + "-" + role + "-session";
					const revision = state().revision;
					const compact = stage === "design" && diagnosis?.design(record, revision);
					const focused = row.planningModel && planning(stage);
					const note = session(source, [compact || prefix(record, focused ? undefined : revision), stageText, roleText,
						"Coordinator handles the workflow, supplied context and external checks. Current evidence: " + (focused ? baseline : stageEvidence),
						"Your only task as " + role + " at " + stage + ": " +
						(stage === "implement" ? "Edit the listed files now. Make the smallest complete fix." :
							focused && stage === "diagnose" ? (role === "explorer" ? "Locate the failure path." : "Pinpoint the failing check.") +
							" No edits. Return one line: path:line | failing input and observed result -> expected result. Use the exact listed path and 1-based line. No Markdown." :
							focused ? "Design the smallest fix and regression check for the observed failure. No edits." :
							"Assess the affected source. Report findings for this stage only, no edits.") +
						" Limit response to 80 words. At verify begin with APPROVED only after confirming the fix, otherwise begin with BLOCKED.",
						row.recovery ? "Independently recheck on the current candidate: " + row.recovery.criterion : "",
						verificationGate(record) ? gateFormat : verificationQA(record) ? qaFormat : "", correction(record, retry),
					].filter(Boolean).join("\n"), record);
					step = stage + "-" + role + "-result";
					if (stage === "implement") copyFiles(source, project, spec.files);
					const rejection = verdict(stage, note, record, retry);
					if (verificationQA(record) && rejection === "declined") row.diagnostic = diagnostic(note);
					if (verificationGate(record) && rejection === "declined") {
						const data = gateDiagnostic(note, row.observations?.length);
						if (data) row.diagnostic = data;
					}
					if (assigned) {
						workflow("finish", agent, verificationGate(record) ?
							role + (rejection ? " declined the candidate." : " approved the candidate.") :
							row.diagnostic ? "QA declined the candidate." : note);
						record.finish = state().history.at(-1).revision;
					}
					if (rejection) {
						step = stage + "-" + role + "-" + rejection;
						record.ok = false;
						if (options.recover && !row.recovery && options.probe && !row.precheckRevision && verificationGate(record)) {
							const target = missingTarget(row.diagnostic, row.observations);
							if (target) {
								reopen("missing", target.criterion);
								break;
							}
						}
						if (options.recover && !row.recovery && options.probe && !row.precheckRevision && verificationQA(record) &&
							["missing-evidence", "uncovered"].includes(row.diagnostic?.cause)) {
							const gaps = row.observations.filter(r => r.observation === null);
							if (gaps.length) {
								reopen("missing", gaps.map(r => r.criterion).join(", ").slice(0, 260));
								break;
							}
						}
						throw Error("Stage result rejected");
					}
					if (diagnosis && stage === "diagnose") diagnosis.remember(note, revision);
					if (retry && verificationQA(record)) record.rechecked = retry.check;
					if (!verificationGate(record)) evidence = (evidence + "\n" + note).slice(-3800);
				}
				if (phase.ok === false) continue;
				step = stage + "-transition";
				const ds = state().scope?.includes("ui") && ["design", "verify"].includes(stage) ? ["--ds", evidence] : [];
				if (stage === "verify") {
					if (row.recovery?.failed.observations) requireThat(row.criteria === policy() &&
						row.recovery.revision === state().revision && candidate(project) === candidate(source));
					if (row.precheckRevision) requireThat(row.criteria === policy() &&
						row.precheckRevision === state().revision && candidate(project) === candidate(source));
					workflow("verify", evidence, ...ds, "--full");
					const event = state().history.at(-1);
					row.checks.isolated = event.isolated;
					requireThat(event.isolated && event.verification.level === "full" && event.scenarios?.[0]?.status === "passed");
					row.revision = event.revision;
					if (row.precheckRevision) requireThat(row.precheckRevision === row.revision);
					row.checks.full = true;
				} else workflow("pass", evidence, ...ds);
				phase.ok = true;
			} finally { phase.elapsedMs ??= elapsed(begin); }
		}
		const final = state();
		requireThat(final.status === "done");
		row.checks.delivered = final.history.at(-1).revision;
		if (row.recovery?.failed.observations) requireThat(row.criteria === policy() && validRecovery(row));
		row.status = "done";
	} catch (error) {
		row.status = "failed";
		row.reason = step;
		if (prepareOnly) throw error;
	} finally {
		row.elapsedMs = elapsed(start);
		rmSync(dir, { recursive: true, force: true });
	}
	if (row.diagnostic) row.failureId = failureId(row);
	return row;
}

if (import.meta.main) {
	const [fixture, task, mode, option, file, ...extra] = process.argv.slice(2);
	if (fixture === "--report") {
		const rows = readFileSync(0, "utf8").split("\n").filter(Boolean).map(JSON.parse);
		console.log(JSON.stringify(report(rows), null, 2));
	} else if (["--recover", "--criteria", "--team-precheck", "--probe", "--planning-model"].includes(option)) {
		const args = process.argv.slice(5);
		const options = {};
		while (args.length) {
			const flag = args.shift();
			if (flag === "--team-precheck" && !options.teamPrecheck) options.teamPrecheck = true;
			else if (flag === "--planning-model" && !options.planningModel && args[0] === sol) options.planningModel = args.shift();
			else if (flag === "--recover" && !options.recover) options.recover = true;
			else {
				requireThat(["--criteria", "--probe"].includes(flag) && !options[flag.slice(2)] && args[0] && !args[0].startsWith("--"));
				options[flag.slice(2)] = resolve(args.shift());
			}
		}
		requireThat(options.criteria && (!options.probe || options.recover) && (!options.teamPrecheck || options.probe));
		console.log(JSON.stringify(await trial(resolve(fixture), task, mode, false, undefined, options)));
	} else {
		requireThat(!extra.length && (option === "--retry" ? !!file : !file && (option === undefined || option === "--prepare")));
		const prior = option === "--retry" ? JSON.parse(read(file)) : undefined;
		console.log(JSON.stringify(await trial(resolve(fixture), task, mode, option === "--prepare", prior)));
	}
}
