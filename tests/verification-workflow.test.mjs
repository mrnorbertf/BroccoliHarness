import { native } from "./native.mjs";
import { titleFixture } from "./title-fixture.mjs";
import { design, review } from "./ui-fixture.mjs";
import { requiredFullChecks } from "../.agents/scripts/check-inventory.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const workflow = fileURLToPath(new URL("../.agents/scripts/workflow.mjs", import.meta.url));

test("[adaptive-execution] Failed or stale checks cannot satisfy the integration gate", t => workflowFixture(t, false));
test("[adaptive-execution] Verification retry reuses eligible successful checks", t => workflowFixture(t, true));

function workflowFixture(t, partial) {
	const temp = mkdtempSync(join(tmpdir(), "broccoli-workflow-checks-"));
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	const project = join(temp, "project");
	const bin = join(temp, "bin");
	const log = join(temp, "checks.log");
	const failFocused = join(temp, "fail-focused");
	const failFull = join(temp, "fail-full");
	mkdirSync(bin);
	writeFileSync(log, "");
	const env = {
		...process.env, PATH: bin + delimiter + process.env.PATH,
		FIXTURE_LOG: log, FIXTURE_FAIL_FULL: failFull, FIXTURE_FAIL_FOCUSED: failFocused,
		npm_lifecycle_script: "pnpm workflow focused", FIXTURE_RUNTIME: "base",
	};

	function invoke(cwd, file, args, status = 0) {
		const result = spawnSync(file, args, { cwd, env, encoding: "utf8" });
		if (result.error) throw result.error;
		assert.equal(result.status, status, result.stderr + result.stdout);
		return result.stdout + result.stderr;
	}
	invoke(temp, native, ["generator", "create", "project"]);
	for (const tool of ["cargo", "rustc"]) {
		writeFileSync(join(bin, tool), "#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho '1.98.0'\n", { mode: 0o755 });
	}
	writeFileSync(join(bin, "pnpm"), `#!/bin/sh
case "$1" in
  --version) echo '11.25.0';;
  install) [ "$2" = --frozen-lockfile ];;
  check:ci) printf 'full\n' >> "$FIXTURE_LOG"
    [ ! -f "$FIXTURE_FAIL_FULL" ] || exit 1
    printf '%s\n' '${requiredFullChecks("product", project, {}).map(name =>
		JSON.stringify({ name, durationMs: 1, status: "passed" })).join("\n")}' >> "$BROCCOLI_CHECK_TIMINGS_FILE";;
  artifacts:validate) echo artifacts >> "$FIXTURE_LOG"; [ ! -f "$FIXTURE_FAIL_FOCUSED" ];;
  roadmap) echo roadmap >> "$FIXTURE_LOG"; sleep 0.3;;
  *) exit 2;;
esac
`, { mode: 0o755 });
	if (!partial) writeFileSync(join(project, ".agents/scripts/check-runner.mjs"), `
import assert from "node:assert/strict";
import { appendFileSync, existsSync, readFileSync } from "node:fs";
assert.deepEqual(process.argv.slice(2), ["product", "focused", "docs"]);
assert.notEqual(process.cwd(), process.env.FIXTURE_TASK);
const source = readFileSync("docs/verification-fixture.md", "utf8").trim();
const failed = existsSync(process.env.FIXTURE_FAIL_FOCUSED);
appendFileSync(process.env.FIXTURE_LOG, "focused " + source + " " + process.env.FIXTURE_RUNTIME + "\\n");
appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({
	name: "Fixture docs", durationMs: 1, status: failed ? "failed" : "passed",
}) + "\\n");
process.exitCode = failed ? 1 : 0;
`);
	const id = "verify-docs";
	const task = join(project, ".work", "trees", id);
	env.FIXTURE_TASK = task;
	// The non-partial fixture replaces the rollback runtime's JavaScript check runner.
	const workflowCommand = (status, action, ...args) => partial
		? invoke(project, native, ["workflow", action, id, ...args], status)
		: invoke(project, process.execPath, [workflow, action, id, ...args], status);
	const run = (...args) => workflowCommand(0, ...args);
	const rejects = (...args) => workflowCommand(1, ...args);
	const git = (cwd, ...args) => invoke(cwd, "git", [
		"-c", "core.hooksPath=/dev/null", "-c", "user.name=Broccoli Test",
		"-c", "user.email=broccoli@example.invalid", "-c", "commit.gpgsign=false", ...args,
	]).trim();
	const history = () => parse(readFileSync(join(project, ".work", id + ".yaml"), "utf8")).history;
	const traces = () => readFileSync(log, "utf8").trimEnd().split("\n");
	function latestStep(expected) {
		const event = history().findLast(item => item.action === "verify");
		assert.equal(event.verification.level, "focused");
		assert.equal(event.verification.steps.find(step => step.name === "Fixture docs")?.status, expected);
	}

	git(project, "init", "-b", "main");
	git(project, "add", ".");
	git(project, "commit", "-m", "Fixture baseline");
	const base = git(project, "rev-parse", "HEAD");
	run("start", "bugfix", "Fix documentation", "--mode", "solo");
	const file = "docs/verification-fixture.md";
	function update(source) {
		writeFileSync(join(task, file), source + "\n");
		git(task, "add", file);
		git(task, "commit", "-m", "Update fixture documentation");
	}
	update("first");
	for (const note of ["Diagnosis", "Design", "Implementation"]) run("pass", note);

	if (partial) {
		writeFileSync(failFocused, "");
		rejects("verify", "Fail Artifacts");
		const cold = history().at(-1);
		run("resume", "Retry failed lane");
		rejects("verify", "Fail again");
		const retry = history().at(-1);
		t.diagnostic("Cold " + cold.verification.durationMs + " ms, failed retry " + retry.verification.durationMs + " ms");
		assert.deepEqual(traces().sort(), ["artifacts", "artifacts", "roadmap"]);
		const reused = retry.verification.steps.find(step => step.name === "Roadmap");
		assert.equal(reused.status, "reused");
		assert.equal(reused.sourceEvidence, cold.evidence);
		writeFileSync(join(project, ".work/reports", id, cold.evidence, "changed"), "changed");
		run("resume", "Evidence changed");
		rejects("verify", "Refresh all checks");
		assert.equal(traces().filter(line => line === "roadmap").length, 2);
		rmSync(failFocused);
		run("resume", "Retry recovered lane");
		run("verify", "Pass remaining checks");
		assert.equal(traces().filter(line => line === "roadmap").length, 2);
		assert.equal(history().at(-1).verification.steps.find(step => step.name === "Artifacts").status, "passed");
		return;
	}

	run("focused");
	env.npm_lifecycle_script = "pnpm workflow verify";
	run("verify", "Reuse focused result");
	latestStep("reused");
	assert.deepEqual(traces(), ["focused first base"]);

	run("back", "verify", "Compare revised candidate");
	run("focused");
	update("second");
	run("verify", "Check changed file");
	latestStep("passed");
	assert.deepEqual(traces().slice(-2), ["focused first base", "focused second base"]);

	run("back", "verify", "Compare changed environment");
	run("focused");
	env.FIXTURE_RUNTIME = "changed";
	writeFileSync(failFocused, "");
	assert.match(rejects("verify", "Check changed environment"), /Focused checks \(1\)/);
	latestStep("failed");
	assert.deepEqual(traces().slice(-2), ["focused second base", "focused second changed"]);
	rmSync(failFocused);
	run("resume", "Fixture failure resolved");
	run("verify", "Retry under the same environment");
	latestStep("passed");
	assert.deepEqual(traces().slice(-2), ["focused second changed", "focused second changed"]);

	run("pass", "Deliver verified candidate");
	const tip = git(task, "rev-parse", "HEAD");
	writeFileSync(failFull, "");
	assert.match(rejects("merge"), /Full CI must pass before merging/);
	assert.equal(git(project, "rev-parse", "HEAD"), base);
	assert.ok(existsSync(task));
	assert.equal(traces().at(-1), "full");
	assert.equal(history().at(-1).action, "integration");
	assert.equal(history().at(-1).status, "blocked");
	rmSync(failFull);
	rejects("merge");
	run("resume", "Resolved integration failure");
	run("verify", "Complete verification after failed integration", "--full");
	run("pass", "Deliver rechecked task");
	run("merge");
	assert.deepEqual(traces().slice(-2), ["full", "full"]);
	assert.equal(history().findLast(e => e.action === "verify").verification.level, "full");
	assert.equal(git(project, "rev-parse", "HEAD"), tip);
	assert.equal(existsSync(task), false);
}

test("a generated web feature cannot deliver a README as its implementation", t => {
	const temp = mkdtempSync(join(tmpdir(), "broccoli-scope-"));
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	const project = join(temp, "project");
	let id = "add-task";
	const run = (cwd, command, args, status = 0) => {
		const result = spawnSync(command, args, { cwd, encoding: "utf8" });
		assert.equal(result.status, status, result.stderr + result.stdout);
		return result.stdout + result.stderr;
	};
	run(temp, native, ["generator", "create", "project"]);
	// A successful custom CI command must not excuse a missing implementation.
	writeFileSync(join(project, "package.json"), JSON.stringify({
		private: true, scripts: { "check:ci": "node title-ci.mjs" },
	}));
	writeFileSync(join(project, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	rmSync(join(project, "pnpm-lock.yaml"));
	titleFixture(project, 'test("[next-task] Version changed", async () => { if (process.env.BROCCOLI_SCENARIO_ID === "next-task") assert.equal((await import("../apps/web/src/existing.ts")).version, 2); });');
	const roadmap = join(project, "ROADMAP.md");
	writeFileSync(roadmap, readFileSync(roadmap, "utf8").replace("first-scenario", id));
	const git = (...args) => run(project, "git", ["-c", "user.name=Test", "-c", "user.email=test@example.invalid",
		"-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", ...args]);
	git("init", "-b", "main");
	git("add", ".");
	git("commit", "-m", "Baseline");
	const task = join(project, ".work", "trees", id);
	const command = (status, action, ...args) => run(project, native, ["workflow", action, id, ...args], status);
	command(0, "start", "feature", "Add a task on Enter", "--scope", "web,ui", "--size", "large");
	const change = join(task, "changes", id);
	mkdirSync(change, { recursive: true });
	writeFileSync(join(change, "proposal.md"), "## Goal\nCreate a task.\n## Why\nSave time.\n## Approach\nSubmit on Enter.\n");
	writeFileSync(join(change, "design.md"), "# Design\nTrim the title on submit per the [proposal](proposal.md).\n");
	writeFileSync(join(change, "ux.md"), "# UX\nKeep focus per the [proposal](proposal.md) and [design](design.md).\n");
	writeFileSync(join(task, "README.md"), "Add a task on Enter.\n");
	for (const stage of ["discovery", "requirements", "design", "implement"])
		command(0, "pass", "ok", ...(stage === "design" ? ["--ds", design] : []));
	assert.match(command(1, "focused"), /Missing implementation/);
	assert.match(command(1, "verify", "ok", "--ds", review(task, id)), /Missing implementation/);
	command(0, "resume", "Check the same candidate with full CI");
	assert.match(command(1, "verify", "ok", "--ds", review(task, id), "--full"), /Missing implementation/);
	assert.match(readFileSync(join(project, ".work/reports", id, "report.md"), "utf8"), /Missing implementation/);
	command(1, "pass", "ok");
	assert.match(readFileSync(roadmap, "utf8"), /## Now\s+- `add-task`/);
	command(0, "back", "implement", "Implement the missing change");
	writeFileSync(join(task, "apps/web/src/task.ts"), "export const title = (text: string) => text.trim();\n");
	command(0, "pass", "Candidate updated");
	assert.match(command(1, "verify", "Retry", "--ds", review(task, id)), /Missing passing tests/);
	command(0, "resume", "Check manual bypass");
	assert.match(command(1, "verify", "Retry", "--ds", review(task, id), "--manual", "Observed trimmed input"), /Missing passing tests/);
	command(0, "back", "implement", "Add a matching test");
	titleFixture(task, 'test("[add-task] Trim title", async () => assert.equal((await import("../apps/web/src/task.ts")).title(" A "), "A"));');
	command(0, "pass", "Test the actual function");
	assert.match(command(0, "verify", "Retry", "--ds", review(task, id), "--manual", "Observed trimmed input"), /active deliver/);

	// A new Workspace writer may inherit an accepted, uncommitted source file.
	id = "next-task";
	const source = join(project, "apps/web/src/existing.ts");
	writeFileSync(source, "export const version = 1;\n");
	command(0, "start", "feature", "Edit a task", "--scope", "web", "--worktree", "off");
	for (let i = 0; i < 4; i++) command(0, "pass", "ok");
	writeFileSync(join(project, "docs/screenshot.png"), "fixture");
	assert.match(command(1, "verify", "Documentation only"), /Missing implementation/);
	command(0, "resume", "Changed the existing file");
	writeFileSync(source, "export const version = 2;\n");
	assert.match(command(0, "verify", "Retry", "--manual", "Checked version 2 in the fixture"), /active deliver/);
});
