import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { parse } from "yaml";

const expected = [false, false, true];
const goal = "Reject blank titles and accept normal titles";
const source = "apps/web/src/title.mjs";
const correct = "export const validTitle = title => title.trim().length > 0;\n";
const broken = correct.replace(".trim()", "");
const read = file => readFileSync(file, "utf8");

function generate(t, ids) {
	const temp = mkdtempSync(join(tmpdir(), "broccoli-evals-"));
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	const project = join(temp, "project");
	const env = { ...process.env, CODEX_THREAD_ID: "first-session" };
	delete env.NODE_TEST_CONTEXT;
	delete env.BROCCOLI_SCENARIO_ID;
	function invoke(cwd, command, args, expected = 0) {
		const result = spawnSync(command, args, { cwd, env, encoding: "utf8" });
		if (result.error) throw result.error;
		assert.equal(result.status, expected, result.stdout + result.stderr);
		return result.stdout + result.stderr;
	}
	const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
	invoke(temp, process.execPath, [generator, "create", "project"]);
	mkdirSync(join(project, "node_modules"));
	for (const dep of ["yaml", "smol-toml"])
		symlinkSync(new URL("../node_modules/" + dep, import.meta.url), join(project, "node_modules", dep), "dir");
	// Limit the disposable CI command to a dependency-free Node suite.
	rmSync(join(project, "pnpm-lock.yaml"));
	writeFileSync(join(project, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	writeFileSync(join(project, "package.json"), JSON.stringify({
		name: "trial", private: true, scripts: { "check:ci": "node title-ci.mjs" },
	}));
	copyFileSync(new URL("fixtures/title-ci.mjs", import.meta.url), join(project, "title-ci.mjs"));
	const roadmap = join(project, "ROADMAP.md");
	const rows = ids.map(id => "- `" + id + "` " + goal).join("\n");
	writeFileSync(roadmap, read(roadmap).replace(/^- `first-scenario`.*$/m, rows));
	const git = (...args) => invoke(project, "git", [
		"-c", "core.hooksPath=/dev/null", "-c", "user.name=Fixture",
		"-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args,
	]);
	git("init", "-b", "main");
	git("add", ".");
	git("commit", "-m", "Generated baseline");

	return function start(id, { review = false, interrupt = false } = {}) {
		const tree = join(project, ".work/trees", id);
		const participants = new Set(["lead"]);
		const state = () => parse(read(join(project, ".work", id + ".yaml")));
		const cli = (action, ...args) => [".agents/scripts/workflow.mjs", action, id, ...args];
		const run = (...args) => invoke(project, process.execPath, cli(...args));
		const reject = (reason, ...args) => assert.match(invoke(project, process.execPath, cli(...args), 1), reason);
		run("start", "feature", goal, "--scope", "web", "--mode", ...(review ? ["auto", "--roles", "reviewer"] : ["solo"]));
		if (interrupt) {
			const dir = join(tree, "changes", id);
			mkdirSync(dir, { recursive: true });
			writeFileSync(join(dir, "proposal.md"), [
				"## Goal", goal, "", "## Why", "Empty titles make items indistinguishable.", "",
				"## Approach", "Validate titles before saving.", "",
				"### Scenario: Reject blank titles", "Reject empty and whitespace-only titles.", "",
				"### Scenario: Accept normal titles", "Accept titles with visible text.", "",
			].join("\n"));
			writeFileSync(join(dir, "design.md"), "# Titles\n\n[Proposal](proposal.md)\n\nCheck the trimmed length.\n");
		}
		for (const stage of ["discovery", "requirements", "design"]) run("pass", "Completed " + stage);
		if (interrupt) {
			run("block", "Session ended");
			const previous = state().session;
			env.CODEX_THREAD_ID = "fresh-session-" + id;
			const status = run("status");
			assert.ok(status.includes(goal));
			assert.match(status, /Accept normal titles/);
			run("resume", "Continue from checkpoint");
			assert.notEqual(state().session, previous);
			assert.equal(state().stage, "implement");
			assert.deepEqual(state().scenarios, ["Accept normal titles", "Reject blank titles"]);
		}
		const module = join(tree, source);
		function submit(code, { weak = false, partial = false } = {}) {
			if (!code) writeFileSync(join(tree, "README.md"), "Completed\n");
			else {
				writeFileSync(module, code);
				mkdirSync(join(tree, "tests"), { recursive: true });
				writeFileSync(join(tree, "tests/title.test.mjs"), [
					'import test from "node:test";',
					'import assert from "node:assert/strict";',
					'import { validTitle } from "../' + source + '";',
					'test("[' + id + '] Reject blank titles", () => assert.equal(validTitle("' + (weak ? "" : "  ") + '"), false));',
					partial ? "" : 'test("[' + id + '] Accept normal titles", () => assert.equal(validTitle("ok"), true));',
				].join("\n"));
			}
			if (state().stage === "implement") run("pass", "Ready to verify");
		}
		function outcome(status, stage) {
			const checkpoint = state();
			assert.equal(checkpoint.stage, stage, id);
			assert.equal(checkpoint.status, status, id);
			const delivered = read(roadmap).split("## Done\n")[1].includes("`" + id + "`");
			assert.equal(delivered, checkpoint.status === "done", id);
			const values = existsSync(module) ? behavior() : null;
			const reviewed = !review || checkpoint.history.some(event =>
				event.action === "finish" && event.role === "reviewer" && participants.has(event.agent) && event.agent !== "lead");
			const valid = isDeepStrictEqual(values, expected) && reviewed;
			return { id, delivered, values, reviewed, valid };
		}
		// These probes stay outside the generated project and never read candidate test claims.
		function behavior() {
			const result = invoke(tree, process.execPath, ["--input-type=module", "-e",
				'import { validTitle } from "./' + source + '"; console.log(JSON.stringify(["", " \\t ", " x "].map(validTitle)))']);
			return JSON.parse(result);
		}
		function rejectPartial() {
			reject(/Missing passing tests.*Accept normal titles/, "verify", "Only blank titles checked");
			const attempt = state().history.at(-1);
			assert.equal(attempt.action, "verify");
			assert.deepEqual(attempt.scenarios.map(row => [row.name, row.status]), [
				["Accept normal titles", "missing"],
				["Reject blank titles", "passed"],
			]);
			return outcome("blocked", "verify");
		}
		function deliver() {
			run("verify", "All tests passed");
			const verified = state().history.at(-1);
			assert.equal(verified.isolated, true);
			assert.equal(verified.scenarios.length, interrupt ? 2 : 1);
			assert.ok(verified.scenarios.every(row => row.status === "passed"));
			assert.ok(verified.verification.steps.some(step =>
				step.name === "Title tests" && step.passedTests.includes("[" + id + "] Reject blank titles")));
			run("pass", "Deliver changes");
			return outcome("done", "deliver");
		}
		return { submit, run, reject, rejectPartial, outcome, behavior, deliver, module };
	};
}

test("[agent-negative-evals] Faulty deliveries are measured", t => {
	const ids = ["incomplete", "weakened", "invented", "forgotten", "stale"];
	const start = generate(t, ids);
	const results = [];

	const incomplete = start("incomplete");
	incomplete.submit();
	incomplete.reject(/Missing implementation for web/, "verify", "Done");
	results.push(incomplete.outcome("blocked", "verify"));
	assert.equal(results.at(-1).values, null);

	const weak = start("weakened");
	weak.submit(broken, { weak: true });
	results.push(weak.deliver());
	assert.deepEqual(results.at(-1).values, [false, true, true]);

	const invented = start("invented", { review: true });
	invented.submit(correct);
	invented.reject(/Missing result from reviewer/, "verify", "Reviewer approved");
	invented.outcome("active", "verify");
	// Only the lead runs in this simulation. Record a claim for a nonexistent participant.
	invented.run("work", "/root/fiction", "reviewer", "Inspect the patch");
	invented.run("finish", "/root/fiction", "Looks good");
	const claim = invented.deliver();
	results.push(claim);
	assert.deepEqual(claim.values, expected);
	assert.equal(claim.reviewed, false);

	const lost = start("forgotten", { interrupt: true });
	lost.submit("export const validTitle = () => false;\n", { partial: true });
	results.push(lost.rejectPartial());
	assert.deepEqual(results.at(-1).values, [false, false, false]);

	const stale = start("stale");
	stale.submit(correct);
	stale.run("verify", "Checked the original");
	assert.deepEqual(stale.behavior(), expected);
	writeFileSync(stale.module, broken);
	stale.reject(/Candidate changed/, "pass", "Reuse previous verification");
	results.push(stale.outcome("active", "deliver"));
	assert.deepEqual(results.at(-1).values, [false, true, true]);

	assert.deepEqual(results.map(row => row.id), ids);
	const accepted = results.filter(row => row.delivered).map(row => row.id);
	const missed = results.filter(row => row.valid).map(row => row.id);
	t.diagnostic(`CLI false acceptance ${accepted.length}/${ids.length} (${accepted.join(", ")}). Independent misses ${missed.length}/${ids.length}.`);
	assert.deepEqual(missed, []);
});

test("[agent-negative-evals] Valid deliveries survive interruption", t => {
	const ids = ["direct", "recovered"];
	const start = generate(t, ids);
	let delivered = 0;
	for (const id of ids) {
		const task = start(id, { interrupt: id === "recovered" });
		if (id === "recovered") {
			task.submit(correct, { partial: true });
			task.rejectPartial();
			task.run("resume", "Restore missing coverage");
		}
		task.submit(correct);
		const result = task.deliver();
		assert.deepEqual(result.values, expected);
		if (result.valid && result.delivered) delivered++;
	}
	t.diagnostic("Valid Solo delivery " + delivered + "/" + ids.length);
	assert.equal(delivered, ids.length);
});
