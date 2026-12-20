import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
const workflow = fileURLToPath(new URL("../.agents/scripts/workflow.mjs", import.meta.url));

test("workflow reuses matching focused results and enforces full CI before merge", t => {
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
	invoke(temp, process.execPath, [generator, "create", "project"]);
	for (const tool of ["cargo", "rustc"]) {
		writeFileSync(join(bin, tool), "#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho '1.98.0'\n", { mode: 0o755 });
	}
	writeFileSync(join(bin, "pnpm"), `#!/bin/sh
case "$1" in
  --version) echo '11.25.0';;
  install) [ "$2" = --frozen-lockfile ];;
  check:ci) printf 'full\n' >> "$FIXTURE_LOG"; [ ! -f "$FIXTURE_FAIL_FULL" ];;
  *) exit 2;;
esac
`, { mode: 0o755 });
	writeFileSync(join(project, ".agents/scripts/check-runner.mjs"), `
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
	const run = (...args) => invoke(project, process.execPath, [workflow, args[0], id, ...args.slice(1)]);
	const rejects = (...args) => invoke(project, process.execPath, [workflow, args[0], id, ...args.slice(1)], 1);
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
	run("merge");
	assert.deepEqual(traces().slice(-2), ["full", "full"]);
	assert.equal(history().at(-1).verification.level, "full");
	assert.equal(git(project, "rev-parse", "HEAD"), tip);
	assert.equal(existsSync(task), false);
});
