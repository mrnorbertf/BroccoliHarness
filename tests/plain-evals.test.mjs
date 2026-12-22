import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

function run(t, kind) {
	const dir = mkdtempSync(join(tmpdir(), "fake-plain-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const grader = join(dir, "grader.mjs"), model = join(dir, "model");
	writeFileSync(grader, `
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
export function prepare(task, source) {
	writeFileSync(join(source, "item"), "broken");
	return { files: ["item"], brief: "Fix item", goal: "Repair", scope: "web", check(root) {
		if (root === source) throw Error();
		const value = readFileSync(join(root, "item"), "utf8");
		const ok = value === "fixed" || process.env.KIND === "green";
		return { ok, passed: +ok, failed: value === "invalid" ? 2 : +!ok, status: +!ok, summary: "private" };
	} };
}
`);
	writeFileSync(model, `#!/usr/bin/env node
const fs = require("node:fs");
const prompt = fs.readFileSync(0, "utf8");
if (fs.readdirSync(".").join() !== "item" || !prompt.includes("Fix item") ||
	/private|Current complete source|Your only task/.test(prompt) || !process.argv.includes("--ephemeral")) process.exit(1);
const kind = process.env.KIND;
if (kind === "hardlink") {
	fs.linkSync("item", "alias");
	fs.writeFileSync("item", "fixed");
} else if (kind === "link") {
	fs.unlinkSync("item");
	fs.symlinkSync("missing", "item");
} else fs.writeFileSync("item", kind === "retry" && fs.readFileSync("item", "utf8") === "partial" ?
	"fixed" : kind === "retry" ? "partial" : kind);
console.log(JSON.stringify({ type: "item.completed", item: { type: "agent_message", text: "Edited" } }));
console.log(JSON.stringify({ type: "turn.completed", usage: { input_tokens: 5, cached_input_tokens: 2, output_tokens: 1 } }));
`, { mode: 0o755 });
	return JSON.parse(execFileSync(process.execPath, ["scripts/plain-evals.mjs", grader, "item"], {
		env: { ...process.env, NODE_TEST_CONTEXT: undefined, KIND: kind, CODEX_APP_RUNTIME_CLI_PATH: model },
	}));
}

test("[accepted-result-cost] Plain Codex uses the matching isolated task and hidden checks", t => {
	const row = run(t, "fixed");
	assert.equal(row.status, "done", row.reason);
	assert.equal(row.mode, "plain");
	assert.equal(row.model, "gpt-6.3-astra");
	assert.equal(row.effort, "low");
	assert.equal(row.sessions.length, 1);
	assert.deepEqual(row.checks, { baseline: 1, passed: 1 });
	const retry = run(t, "retry");
	assert.equal(retry.status, "done", retry.reason);
	for (const key of ["input", "prompt", "grader"]) {
		assert.match(row[key], /^[a-f0-9]{64}$/);
		assert.equal(row[key], retry[key]);
	}
	assert.deepEqual(retry.sessions.map(s => s.uncached), [3, 3]);
	assert.doesNotMatch(JSON.stringify(retry), /private/);
});

test("Plain evaluation stops on invalid evidence and caps corrections", t => {
	for (const [kind, sessions] of [["green", 0], ["invalid", 1], ["link", 1], ["hardlink", 1], ["broken", 2]]) {
		const row = run(t, kind);
		assert.equal(row.status, "failed", kind);
		assert.equal(row.sessions.length, sessions, kind);
		assert.notEqual(row.checks.passed, 1);
	}
});
