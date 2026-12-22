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
import { confirmed, correction, diagnostic, failureId, qaFormat, retryContext, verificationQA } from "./mode-retry.mjs";
export { correction, diagnostic, failureId, retryContext };

const root = fileURLToPath(new URL("../", import.meta.url));
const model = "gpt-6.3-astra";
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
const assisted = r => "retryOf" in r || "recheck" in r ||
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
	if (assisted(row) && !confirmed(row, runs)) return false;
	const route = mode === "solo" && row.entry === "implement" && !required.length ? stages.slice(2) : stages;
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
			r.grader === grader && r.model === model && r.effort === effort);
		const comparable = live(row) && [task, input, prompt, grader, model, effort].every(Boolean) &&
			modes.every(m => matches.some(r => live(r) && !assisted(r) && r.mode === m));
		const accepted = comparable && delivered(row, runs);
		const { diagnostic: _, recheck: _recheck, ...visible } = row;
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
		const sessions = rows.flatMap(r => r.sessions ?? []).map(tokens);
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
			realpathSync(path) === path && lstatSync(path).isFile());
		mkdirSync(dirname(join(to, file)), { recursive: true });
		writeFileSync(join(to, file), readFileSync(path));
	}
}

function setup(dir, fixture, task, mode, row) {
	const source = join(dir, "source"), project = join(dir, "trial");
	mkdirSync(source);
	const spec = fixture.prepare(task, source);
	const { files, goal, scope, brief, guide, title = goal } = spec;
	const common = [brief, guide, "Work only on these local files: " + files.join(", "),
		"No network, delegation, installs, workflow commands or Git. The coordinator runs independent tests.",
		"Report concise evidence and limitations. Never claim tests you haven't observed."].join("\n");
	row.input = hash([files.map(f => [f, read(join(source, f))]), title, goal, scope, row.grader]);
	row.prompt = hash([common, model, "low"]);
	run(dir, process.execPath, join(root, "scripts/broccoli.mjs"), "create", "starter");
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
	put("openspec/changes/trial/specs/trial/spec.md", [
		"## MODIFIED Requirements", "### Requirement: " + title, brief, "#### Scenario: " + title,
		"- **WHEN** the reported operation is repeated", "- **THEN** " + brief, "",
	].join("\n"));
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
	const workflow = (action, ...args) => run(project, "pnpm", "workflow", action, "trial", ...args);
	const options = ["--route", "bugfix", "--files", files.join(","), "--scope", scope,
		"--mode", mode, "--source", "owner", "--model", model, "--effort", "low"];
	const plan = JSON.parse(run(project, process.execPath, ".agents/scripts/plan.mjs", goal, "--id", "trial", ...options));
	requireThat(!plan.blockers.length && plan.mode === mode);
	workflow("start", "adaptive", goal, ...options, "--worktree", "off");
	const state = () => parse(read(join(project, ".work/trial.yaml")));
	row.entry = state().stage;
	requireThat(row.entry === plan.stages[0]);
	row.required = state().adaptive.agents.filter(a => a.role !== "lead").map(({ role, stage }) => ({ role, stage }));
	for (const role of state().roles ?? []) {
		if (!row.required.some(a => a.role === role))
			row.required.push({ role, stage: role === "release" ? "deliver" : role === "explorer" ? "diagnose" : "verify" });
	}
	return { source, project, spec, workflow, state, common };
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
		record.stage === "implement" ? "workspace-write" : "read-only", "-m", model,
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

export async function trial(path, task, mode, prepareOnly = false, prior) {
	requireThat(/^[a-z][a-z0-9-]*$/.test(task) && modes.includes(mode));
	const dir = realpathSync(mkdtempSync(join(tmpdir(), "mode-eval-")));
	const row = { task, mode, model, effort: "low", status: "incomplete", sessions: [], phases: [],
		checks: {}, costUsd: null };
	const start = performance.now();
	let step = "setup";
	try {
		row.grader = hash(read(path));
		const fixture = { ...await import(pathToFileURL(path)), path };
		const { source, project, spec, workflow, state, common } = setup(dir, fixture, task, mode, row);
		step = "retry-controls";
		const retry = prior === undefined ? null : retryContext(prior, row);
		if (retry) {
			row.retryOf = retry.id;
			row.recheck = retry.check;
		}
		row.setupMs = elapsed(start);
		if (prepareOnly) return { ...row, status: "prepared", elapsedMs: elapsed(start) };
		const prefix = trialContext(source, spec, common);
		const contracts = new Map();
		function contract(path) {
			if (!contracts.has(path)) contracts.set(path, read(join(project, path)));
			return contracts.get(path);
		}
		let evidence = "";
		for (const stage of stages.slice(stages.indexOf(row.entry))) {
			const phase = { stage };
			row.phases.push(phase);
			const begin = performance.now();
			try {
				step = stage;
				requireThat(state().stage === stage);
				if (stage === row.entry || stage === "verify") {
					step = stage + "-boundary";
					const result = spec.check(project);
					phase.testMs = elapsed(begin);
					if (stage === row.entry) {
						requireThat(!result.ok && result.status === 1 && result.failed > 0 && !result.passed);
						row.checks.baseline = result.failed;
					} else {
						row.checks.passed = result.passed;
						requireThat(result.ok && !result.failed && result.passed === row.checks.baseline);
					}
					evidence = result.summary;
				}
				const stageEvidence = evidence;
				const jobs = row.required.filter(a => a.stage === stage);
				if (!jobs.length && ["design", "implement"].includes(stage)) jobs.push({ role: "lead" });
				for (const { role } of jobs) {
					const assigned = role !== "lead";
					const agent = !assigned || (mode === "solo" && role !== "reviewer") ? "lead" : role + "-" + stage;
					const record = { agent, stage, role, assigned, usage: null };
					row.sessions.push(record);
					step = stage + "-" + role + "-work";
					if (assigned) {
						workflow("work", agent, role, spec.goal);
						record.work = state().history.at(-1).revision;
					}
					const stageText = contract(".agents/stages/" + stage + "/CONTEXT.md");
					const roleText = contract(".codex/agents/" + role + ".toml").split('"""')[1];
					step = stage + "-" + role + "-session";
					const note = session(source, [prefix(record, state().revision), stageText, roleText,
						"Coordinator handles the workflow, supplied context and external checks. Current evidence: " + stageEvidence,
						"Your only task as " + role + " at " + stage + ": " +
						(stage === "implement" ? "Edit the listed files now. Make the smallest complete fix." :
							"Assess the affected source. Report findings for this stage only, no edits.") +
						" Limit response to 80 words. At verify begin with APPROVED only after confirming the fix, otherwise begin with BLOCKED.",
						verificationQA(record) ? qaFormat : "", correction(record, retry),
					].filter(Boolean).join("\n"), record);
					step = stage + "-" + role + "-result";
					if (stage === "implement") copyFiles(source, project, spec.files);
					const rejection = verdict(stage, note, record, retry);
					if (verificationQA(record) && rejection === "declined") row.diagnostic = diagnostic(note);
					if (assigned) {
						workflow("finish", agent, row.diagnostic ? "QA declined the candidate." : note);
						record.finish = state().history.at(-1).revision;
					}
					if (rejection) {
						step = stage + "-" + role + "-" + rejection;
						record.ok = false;
						throw Error("Stage result rejected");
					}
					if (retry && verificationQA(record)) record.rechecked = retry.check;
					evidence = (evidence + "\n" + note).slice(-3800);
				}
				step = stage + "-transition";
				const ds = state().scope?.includes("ui") && ["design", "verify"].includes(stage) ? ["--ds", evidence] : [];
				if (stage === "verify") {
					workflow("verify", evidence, ...ds, "--full");
					const event = state().history.at(-1);
					row.checks.isolated = event.isolated;
					requireThat(event.isolated && event.verification.level === "full" && event.scenarios?.[0]?.status === "passed");
					row.revision = event.revision;
					row.checks.full = true;
				} else workflow("pass", evidence, ...ds);
				phase.ok = true;
			} finally { phase.elapsedMs = elapsed(begin); }
		}
		const final = state();
		requireThat(final.status === "done");
		row.checks.delivered = final.history.at(-1).revision;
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
	} else {
		requireThat(!extra.length && (option === "--retry" ? !!file : !file && (option === undefined || option === "--prepare")));
		const prior = option === "--retry" ? JSON.parse(read(file)) : undefined;
		console.log(JSON.stringify(await trial(resolve(fixture), task, mode, option === "--prepare", prior)));
	}
}
