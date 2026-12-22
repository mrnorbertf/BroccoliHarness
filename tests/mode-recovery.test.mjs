import assert from "node:assert/strict";
import { test } from "node:test";
import { runRecovery, withControls } from "./fixtures/mode-recovery.mjs";

function run(t, kind) {
	return runRecovery(t, { kind, model: `
const fresh = prompt.includes("Independently recheck");
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate,
	process.env.KIND === "defect" && !fresh ? "partial" : "fixed");
const block = prompt.includes("as qa at verify") && process.env.KIND !== "defect" &&
	(!prompt.includes("Observed zero") || process.env.KIND === "exhaust");
const note = block ? "BLOCKED coverage missing-evidence" : "APPROVED Reset tested";
` });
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
