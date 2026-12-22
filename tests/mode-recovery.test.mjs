import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { report } from "../scripts/mode-evals.mjs";

function run(t, kind) {
	const dir = mkdtempSync(join(tmpdir(), "simulated-mode-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const fixture = `
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
function check(root) {
	const ok = readFileSync(join(root, "counter.js"), "utf8") === "fixed";
	return { ok, status: +!ok, passed: +ok, failed: +!ok, summary: ok ? "passed" : "failed reset" };
}
export function prepare(task, root) {
	writeFileSync(join(root, "counter.js"), "broken");
	return { files: ["counter.js"], goal: "Fix counter reset", scope: "web", brief: "Reset clears the counter", check };
}
if (import.meta.main) console.log(JSON.stringify(check(process.argv[4])));
`;
	const grader = createHash("sha256").update(JSON.stringify(fixture)).digest("hex");
	const row = { criterion: "Reset clears the counter", check: "Reset", source: "counter.test", observation: null };
	writeFileSync(join(dir, "grader.mjs"), fixture);
	writeFileSync(join(dir, "criteria.json"), JSON.stringify({ grader, tasks: { counter: { passed: 1, rows: [row] } } }));
	writeFileSync(join(dir, "probe.mjs"), 'export const probe = () => ' + JSON.stringify([{ ...row, observation: "Observed zero" }]));
	writeFileSync(join(dir, "model"), `#!/usr/bin/env node
const fs = require("node:fs");
const prompt = fs.readFileSync(0, "utf8");
const fresh = prompt.includes("Independently recheck");
if (prompt.includes("at implement: Edit")) fs.writeFileSync("counter.js",
	process.env.KIND === "defect" && !fresh ? "partial" : "fixed");
const block = prompt.includes("as qa at verify") && process.env.KIND !== "defect" &&
	(!prompt.includes("Observed zero") || process.env.KIND === "exhaust");
console.log(JSON.stringify({ type: "item.completed", item: { type: "agent_message",
	text: block ? "BLOCKED coverage missing-evidence" : "APPROVED Reset tested" } }));
console.log(JSON.stringify({ type: "turn.completed", usage: { input_tokens: 3, cached_input_tokens: 1, output_tokens: 1 } }));
`, { mode: 0o755 });
	return JSON.parse(execFileSync(process.execPath, ["scripts/mode-evals.mjs", join(dir, "grader.mjs"), "counter", "team",
		"--recover", "--criteria", join(dir, "criteria.json"), "--probe", join(dir, "probe.mjs")], {
		env: { ...process.env, NODE_TEST_CONTEXT: undefined, CODEX_APP_RUNTIME_CLI_PATH: join(dir, "model"), KIND: kind },
	}));
}

function withControls(row, criteria = row.criteria) {
	const controls = ["solo", "auto"].map(mode => {
		const { recovery, ...control } = row;
		return { ...control, criteria, mode, status: "failed", sessions: [] };
	});
	return report([...controls, row]);
}

test("[qa-evidence-recovery] A verified defect reopens implementation and invalidates approval", t => {
	const row = run(t, "defect");
	assert.equal(row.status, "done", row.reason);
	assert.equal(row.recovery.kind, "defect");
	assert.notEqual(row.recovery.revision, row.revision);
	assert.deepEqual(row.recovery.failed.sessions.map(s => s.stage), ["implement"]);
	assert.deepEqual(row.phases.map(p => p.stage), ["diagnose", "design", "implement", "verify", "deliver"]);
	assert.ok(row.checks.isolated && row.checks.full);
	const summary = () => withControls(row);
	assert.ok(summary().attempts.at(-1).accepted);
	assert.deepEqual(summary().totals.map(t => t.attempts), [1, 1, 1]);
	assert.ok(withControls(row, "different-policy").attempts.every(r => !r.comparable));
	assert.equal(summary().totals.at(-1).output, row.sessions.length + 1);
	row.input = "changed";
	assert.equal(summary().attempts.at(-1).accepted, false);
});

test("Only verification repeats for missing evidence", t => {
	const row = run(t, "missing");
	assert.equal(row.status, "done", row.reason);
	assert.equal(row.recovery.revision, row.revision);
	assert.deepEqual(row.recovery.failed.sessions.map(s => s.stage), ["verify"]);
	assert.notEqual(row.recovery.failed.sessions[0].prompt, row.sessions.find(s => s.role === "qa").prompt);
	assert.equal(row.observations[0].observation, "Observed zero");
	assert.ok(withControls(row).attempts.at(-1).accepted);
	assert.doesNotMatch(JSON.stringify(withControls(row)), /Observed zero|Reset clears|diagnostic|missing-evidence/);
});

test("A second QA rejection exhausts the continuation", t => {
	const row = run(t, "exhaust");
	assert.equal(row.reason, "verify-qa-declined");
	assert.equal(row.recovery.kind, "missing");
	assert.equal(row.checks.delivered, undefined);
	const totals = withControls(row).totals.at(-1);
	assert.equal(totals.attempts, 1);
	assert.equal(totals.accepted, 0);
	assert.equal(totals.elapsedMs, row.elapsedMs);
	assert.equal(totals.output, row.sessions.length + row.recovery.failed.sessions.length);
});
