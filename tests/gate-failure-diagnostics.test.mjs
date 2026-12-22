import assert from "node:assert/strict";
import { test } from "node:test";
import { failureId, gateDiagnostic, missingTarget } from "../scripts/mode-retry.mjs";
import { reset, runRecovery, withControls } from "./fixtures/mode-recovery.mjs";

const schema = { criterion: "Response schema is stable", check: "Schema", source: "schema.test", observation: null };
const observedReset = { ...reset, observation: "Observed zero" };
const observedSchema = { ...schema, observation: "Observed compatible response" };
const privateText = "private-verbatim-gate-output";

function trial(t, { role, first, second = "APPROVED Rechecked", rows = [observedReset, schema], updates = [observedSchema] }) {
	return runRecovery(t, {
		file: "auth-counter.js", scope: "api", rows, updates,
		model: `
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate, "fixed");
const gate = prompt.includes(${JSON.stringify("Your only task as " + role + " at verify:")});
const qa = prompt.includes("Your only task as qa at verify:");
if (gate || qa) {
	const assert = require("node:assert/strict");
	assert.ok(!prompt.includes("BLOCKED coverage missing-evidence."));
	assert.ok(prompt.includes("no trailing punctuation"));
	assert.ok(prompt.split("\\n").includes(qa ? "BLOCKED <check> <cause>" : "BLOCKED <check> <cause> [index]"));
	assert.equal(prompt.split("\\n").includes("BLOCKED coverage missing-evidence"), qa);
	if (gate) {
		assert.ok(prompt.includes("1-based index"));
		assert.ok(prompt.includes('"index":2,"criterion":"Response schema is stable"'));
	}
}
const fresh = prompt.includes("Independently recheck");
const note = gate ? (fresh ? ${JSON.stringify(second)} : ${JSON.stringify(first)}) : "APPROVED Tested";
`,
	});
}

test("[gate-failure-diagnostics] Reviewer and contract declines retain bounded diagnostics", async t => {
	await t.test("Reviewer diagnoses an actionable decline without leaking raw output", t => {
		const row = trial(t, { role: "reviewer", first: "BLOCKED permissions stale-state 1\n" + privateText });
		assert.equal(row.status, "failed");
		assert.equal(row.reason, "verify-reviewer-declined");
		assert.deepEqual(row.diagnostic, { check: "permissions", cause: "stale-state", criterion: 1 });
		assert.equal(row.recovery, undefined);
		const summary = withControls(row);
		assert.equal(summary.attempts.at(-1).reason, row.reason);
		assert.doesNotMatch(JSON.stringify(summary), /diagnostic|stale-state|private-verbatim-gate-output|Observed zero/);
		const { diagnostic, ...legacy } = row;
		assert.deepEqual(withControls(legacy).attempts.at(-1), summary.attempts.at(-1));
	});

	await t.test("Contract rejects a malformed index and leaves the diagnostic absent", t => {
		const row = trial(t, { role: "contract", first: "BLOCKED schema missing-evidence 02" });
		assert.equal(row.reason, "verify-contract-declined");
		assert.equal(row.diagnostic, undefined);
		assert.equal(row.recovery, undefined);
	});

	await t.test("Unknown fields and ambiguous or observed criteria do not instruct recovery", () => {
		for (const note of [
			"BLOCKED contract missing-evidence 1", "BLOCKED schema unknown 1",
			"BLOCKED schema missing-evidence 0", "BLOCKED schema missing-evidence 3",
			"BLOCKED schema missing-evidence 2 reviewer", "BLOCKED schema missing-evidence 99999999999999999999",
		]) assert.equal(gateDiagnostic(note, 2), undefined, note);
		const indexed = gateDiagnostic("BLOCKED schema missing-evidence 1", 2);
		assert.equal(missingTarget(indexed, [observedReset, schema]), undefined);
		const singular = gateDiagnostic("BLOCKED schema missing-evidence", 2);
		assert.equal(missingTarget(singular, [reset, schema]), undefined);
		assert.equal(missingTarget(singular, [observedReset, schema]), schema);
		assert.equal(missingTarget(singular, [observedReset, observedSchema]), undefined);
	});
});

test("[gate-failure-diagnostics] Evidence recovery repeats the declining gate on the same revision", async t => {
	for (const role of ["reviewer", "contract"]) {
		await t.test(role + " resumes with an independent recheck and full verification", t => {
			const check = role === "reviewer" ? "coverage" : "schema";
			const first = "BLOCKED " + check + " missing-evidence" + (role === "contract" ? " 2" : "");
			const row = trial(t, { role, first: first + "\n" + privateText });
			assert.equal(row.status, "done", row.reason);
			const { recovery } = row;
			assert.equal(recovery.kind, "missing");
			assert.equal(recovery.criterion, schema.criterion);
			assert.equal(recovery.revision, row.revision);
			assert.equal(recovery.failed.reason, "verify-" + role + "-declined");
			assert.deepEqual(recovery.failed.observations, [observedReset, schema]);
			assert.deepEqual(recovery.failed.diagnostic, {
				check, cause: "missing-evidence", ...(role === "contract" ? { criterion: 2 } : {}),
			});
			const failed = recovery.failed.sessions.at(-1);
			const fresh = row.sessions.find(s => s.stage === "verify" && s.role === role);
			assert.equal(failed.role, role);
			assert.equal(failed.work, row.revision);
			assert.equal(fresh.work, row.revision);
			assert.notEqual(failed.prompt, fresh.prompt);
			assert.notEqual(failed.agent, fresh.agent);
			assert.equal(row.observations[1].observation, observedSchema.observation);
			assert.ok(row.checks.isolated && row.checks.full);
			assert.ok(row.sessions.some(s => s.stage === "verify" && s.role === "qa" && s.ok));
			assert.ok(row.sessions.some(s => s.stage === "verify" && s.role === "reviewer" && s.ok && s.agent !== "lead"));
			assert.equal(row.checks.delivered, row.revision);
			const summary = withControls(row);
			assert.ok(summary.attempts.at(-1).accepted);
			assert.equal(summary.totals.at(-1).output, row.sessions.length + recovery.failed.sessions.length);
			assert.doesNotMatch(JSON.stringify(summary), /diagnostic|missing-evidence|private-verbatim-gate-output|Observed compatible response/);
			assert.equal(withControls({ ...row, criteria: "changed" }).attempts.at(-1).accepted, false);
			const spoofed = structuredClone(row);
			const attempt = spoofed.recovery;
			const otherRole = role === "reviewer" ? "contract" : "reviewer";
			attempt.failed.sessions.at(-1).role = otherRole;
			attempt.failed.reason = "verify-" + otherRole + "-declined";
			const { fingerprint, ...payload } = attempt;
			attempt.fingerprint = failureId(payload);
			assert.equal(withControls(spoofed).attempts.at(-1).accepted, false);
		});
	}

	await t.test("An unrelated probe observation cannot resolve the selected row", t => {
		const row = trial(t, { role: "contract", first: "BLOCKED schema missing-evidence 2",
			rows: [reset, schema], updates: [observedReset] });
		assert.equal(row.status, "failed");
		assert.equal(row.recovery.failed.reason, "verify-contract-declined");
		assert.equal(row.observations[1].observation, null);
		assert.ok(!row.sessions.some(s => s.stage === "verify" && s.role === "contract"));
		assert.equal(row.checks.full, undefined);
	});

	await t.test("A second explicit decline exhausts recovery", t => {
		const decline = "BLOCKED coverage missing-evidence";
		const row = trial(t, { role: "reviewer", first: decline, second: decline });
		assert.equal(row.reason, "verify-reviewer-declined");
		assert.equal(row.recovery.failed.reason, row.reason);
		assert.equal(row.sessions.filter(s => s.stage === "verify" && s.role === "reviewer").length, 1);
		assert.equal(row.checks.delivered, undefined);
		assert.equal(withControls(row).attempts.at(-1).accepted, false);
	});
});
