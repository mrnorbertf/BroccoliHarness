import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { reset, runRecovery, withControls } from "./fixtures/mode-recovery.mjs";

const model = `
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate, "fixed");
const block = prompt.includes(" at verify: Assess") && !prompt.includes("Observed zero");
const note = block ? "BLOCKED coverage missing-evidence" : "APPROVED Reset tested";
`;

test("[team-stage-cost] Team collects trusted gaps before dispatching verification", t => {
	const row = runRecovery(t, { scope: "api", teamPrecheck: true, model });
	assert.equal(row.status, "done", row.reason);
	assert.equal(row.recovery, undefined);
	assert.equal(row.precheckRevision, row.revision);
	assert.deepEqual(row.sessions.filter(s => s.stage === "verify").map(s => s.role).sort(), ["contract", "qa", "reviewer"]);
	const accepted = () => withControls(row).attempts.at(-1).accepted;
	assert.ok(accepted());
	row.required = row.required.filter(s => s.role !== "reviewer");
	row.sessions = row.sessions.filter(s => s.role !== "reviewer");
	assert.equal(accepted(), false);
});

test("Invalid Team evidence leaves a gap without repeating the probe or overriding a decline", t => {
	const row = runRecovery(t, { teamPrecheck: true, model, updates: [{ ...reset, observation: "Observed zero", extra: true }] });
	assert.equal(row.status, "failed");
	assert.equal(row.reason, "verify-qa-declined");
	assert.equal(row.observations[0].observation, null);
	assert.ok(row.precheckRevision);
	assert.equal(row.recovery, undefined);
});

test("Team precheck requires the complete recovery policy", () => {
	const flags = [["--recover"], ["--criteria", "criteria.json"], ["--probe", "probe.mjs"]];
	for (const missing of flags) {
		const { status } = spawnSync(process.execPath, [
			"scripts/mode-evals.mjs", "fixture.mjs", "counter", "team", "--team-precheck",
			...flags.filter(flag => flag !== missing).flat(),
		]);
		assert.equal(status, 1);
	}
});
