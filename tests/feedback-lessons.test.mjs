import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const feedback = new URL("../.agents/scripts/feedback.mjs", import.meta.url);
const harness = new URL("../scripts/feedback.mjs", import.meta.url);

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-feedback-lesson-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	mkdirSync(join(cwd, ".work"));
	writeFileSync(join(cwd, "package.json"), '{"version":"0.4.0"}\n');
	writeFileSync(join(cwd, ".work/lesson.yaml"), "version: 1\nchange: lesson\nstage: verify\nhistory: []\n");
	return cwd;
}

function run(cwd, script, args, status = 0) {
	const result = spawnSync(script === harness ? native : process.execPath, [script === harness ? "feedback" : fileURLToPath(script), ...args], { cwd, encoding: "utf8" });
	assert.equal(result.status, status, result.stderr + result.stdout);
	return result.stdout + result.stderr;
}

test("both feedback CLIs accept lessons and keep the text local", (t) => {
	const cwd = fixture(t);
	run(cwd, feedback, ["add", "lesson", "friction", "legacy-note", "Legacy plain observation"]);
	const lesson = ["add", "lesson", "friction", "private-pattern", "Private observation"];
	run(cwd, harness, [...lesson, "--cause", "Private cause", "--proposal", "Private proposal"]);
	const review = run(cwd, feedback, ["review"]);
	assert.match(review, /Legacy plain observation/);
	assert.match(review, /Private observation[\s\S]*Cause · Private cause[\s\S]*Proposal · Private proposal/);

	run(cwd, feedback, ["export"]);
	const json = readFileSync(join(cwd, ".work/feedback-export.json"), "utf8");
	assert.doesNotMatch(json, /private|lesson|cause|proposal|legacy/i);
	const expected = {
		version: 1,
		tasks: 1,
		groups: [{ signal: "note.friction", stage: "all", events: 2, tasks: 1 }],
	};
	assert.deepEqual(JSON.parse(json), expected);
	const receiver = fixture(t);
	run(receiver, harness, ["connect", cwd]);
	assert.doesNotMatch(run(receiver, harness, ["collect"]), /private|legacy/i);
	assert.deepEqual(
		JSON.parse(readFileSync(join(receiver, ".work/feedback-imports/1.json"), "utf8")),
		expected,
	);
});

test("lesson options require one short cause and proposal before writing", (t) => {
	const cwd = fixture(t);
	const lesson = ["add", "lesson", "failure", "test-failure", "Checks failed"];
	for (const options of [
		["--cause", "A cause"],
		["--proposal", "A proposal"],
		["--cause", "First", "--cause", "Second"],
		["--cause", " ", "--proposal", "A proposal"],
		["--cause", "A cause", "--proposal", "Two\nlines"],
		["--cause", "x".repeat(241), "--proposal", "A proposal"],
	]) {
		run(cwd, feedback, [...lesson, ...options], 1);
	}
	assert.equal(existsSync(join(cwd, ".work/feedback.jsonl")), false);
});

test("workflow reminders request a lesson on setbacks and recovered completion", (t) => {
	const cwd = fixture(t);
	const result = spawnSync(process.execPath, ["--input-type=module", "-e",
		"import { recordFeedback } from " + JSON.stringify(feedback.href) + ";\n" + String.raw`
		const task = { change: "lesson", stage: "verify", history: [] };
		function record(action, status, pattern) {
			task.history.push({
				at: "2026-12-20T01:02:03.000Z", stage: "verify", action, status,
				result: "Private workflow result",
			});
			recordFeedback(task, pattern);
		}
		record("verify", "active", "verify.passed");
		record("verify", "blocked", "verify.preflight");
		record("resume", "active");
		record("verify", "blocked", "verify.isolation");
		record("resume", "active");
		record("pass", "done");
	`], { cwd, encoding: "utf8" });
	assert.equal(result.status, 0, result.stderr);
	const reminders = result.stdout.match(/--cause "Cause" --proposal "Proposal"/g);
	assert.equal(reminders?.length, 3);
	const journal = readFileSync(join(cwd, ".work/feedback.jsonl"), "utf8");
	assert.doesNotMatch(journal + result.stdout, /Private workflow result/);
	run(cwd, feedback, ["export"]);
	const snapshot = readFileSync(join(cwd, ".work/feedback-export.json"), "utf8");
	assert.equal(journal.match(/"pattern":"verify\.failed"/g)?.length, 2);
	assert.match(run(cwd, feedback, ["report"]), /verify\.preflight/);
	assert.match(journal, /verify\.preflight/);
	assert.match(journal, /verify\.isolation/);
	assert.doesNotMatch(snapshot, /verify\.(preflight|isolation)/);
	assert.equal(JSON.parse(snapshot).groups.find(group => group.signal === "verify.failed").events, 2);
});
