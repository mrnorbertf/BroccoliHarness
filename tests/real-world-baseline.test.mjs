import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { stringify } from "yaml";

const cli = fileURLToPath(new URL("../scripts/real-world-baseline.mjs", import.meta.url));
const fixture = t => {
	const root = mkdtempSync(join(tmpdir(), "private-project-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	mkdirSync(join(root, ".work"));
	return root;
};
const at = seconds => new Date(seconds * 1000).toISOString();
const event = (seconds, action, status = "active", extra = {}) => ({ at: at(seconds), action, status, ...extra });
const checkpoint = (root, history) => {
	const path = join(root, ".work/private-task.yaml");
	writeFileSync(path, stringify({ version: 1, change: "private-task", history }));
	return path;
};
const run = (...args) => spawnSync(process.execPath, [cli, ...args], { encoding: "utf8" });

test("[real-world-baseline] Aggregate workflow timing and evidence without private identifiers", t => {
	const root = fixture(t);
	const path = checkpoint(root, [
		event(0, "start"),
		event(10, "work", "active", { agent: "lead", result: "Read .agents/skills/private/SKILL.md, DESIGN.md and https://private.example" }),
		event(12, "finish", "active", { agent: "lead" }),
		event(20, "block", "blocked"),
		event(30, "resume"),
		event(40, "verify", "blocked", { verification: {
			level: "focused", reason: "secret-token", durationMs: 2000, sourceDurationMs: 50000,
			steps: [{ name: "secret-test-name", status: "failed", durationMs: 50 }],
		} }),
		event(50, "resume"),
		event(60, "back"),
		event(61, "work", "active", { role: "reviewer", agent: "private-agent", revision: "private-revision" }),
		event(62, "finish", "active", { role: "reviewer", agent: "private-agent", revision: "private-revision" }),
		event(63, "verify", "active", { revision: "private-revision" }),
		event(70, "pass", "done", { revision: "private-revision" }),
	]);
	writeFileSync(path, readFileSync(path, "utf8") + "legacy: !private secret-value\n");
	const feedback = join(root, ".work/feedback.jsonl");
	writeFileSync(feedback, JSON.stringify({
		source: "explicit", task: "private-task", stage: "verify", pattern: "private-pattern",
		category: "correction", observation: "private note", at: at(61),
	}) + "\n");
	const usage = join(root, "private-usage.json");
	writeFileSync(usage, JSON.stringify({ inputTokens: 10, costUsd: 0.01, secret: "secret-token" }));
	const inputs = [path, feedback, usage].map(file => readFileSync(file, "utf8"));
	const result = run(root, "--usage", usage);
	assert.equal(result.status, 0, result.stderr);
	assert.doesNotMatch(result.stdout, /private|secret|1970/);
	assert.equal(result.stderr, "");
	const [row] = JSON.parse(result.stdout).cohorts;
	assert.deepEqual(row.time, { elapsedMs: 70000, blockedMs: 20000, verificationMs: 2000, otherMs: 48000,
		timedTasks: 1, reportedVerificationMs: 2000, timedVerificationRuns: 1, unallocatedVerificationMs: 0 });
	assert.equal(row.activity.work, 2);
	assert.equal(row.activity.finish, 2);
	assert.equal(row.activity.leadWork, 1);
	assert.equal(row.activity.leadFinish, 1);
	assert.equal(row.activity.returns, 1);
	assert.equal(row.evidence.failedSteps, 1);
	assert.equal(row.tasks.doneWithRecordedReviewer, 1);
	assert.deepEqual(row.references, { skillMentions: 1, guideMentions: 1, externalMentions: 1 });
	assert.equal(row.feedback.correction, 1);
	assert.deepEqual(row.usage, { inputTokens: 10, outputTokens: null, costUsd: 0.01 });
	assert.deepEqual([path, feedback, usage].map(file => readFileSync(file, "utf8")), inputs);
});

test("[real-world-baseline] Show gaps in baseline coverage", t => {
	const root = fixture(t);
	checkpoint(root, [event(0, "start"), event(10, "verify"), { at: "bad", action: "work", status: "active" }]);
	const result = run(root);
	assert.equal(result.status, 0, result.stderr);
	const [row] = JSON.parse(result.stdout).cohorts;
	assert.equal(row.time.timedTasks, 0);
	assert.equal(row.time.elapsedMs, null);
	assert.equal(row.time.reportedVerificationMs, null);
	assert.equal(row.evidence.attempts, 1);
	assert.equal(row.feedback, null);
	assert.deepEqual(row.usage, { inputTokens: null, outputTokens: null, costUsd: null });
	const failure = run(join(root, "private-missing-path"));
	assert.equal(failure.status, 1);
	assert.doesNotMatch(failure.stderr, /private/);
});
