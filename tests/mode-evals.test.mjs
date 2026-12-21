import assert from "node:assert/strict";
import { test } from "node:test";
import { report } from "../scripts/mode-evals.mjs";

function sample(mode) {
	const stages = ["diagnose", "design", "implement", "verify", "deliver"];
	const roles = mode === "team" ? ["implementer", "architect", "implementer", "qa"] :
		mode === "auto" ? ["implementer", "lead", "lead"] : [null, "lead", "lead"];
	const sessions = roles.flatMap((role, i) => role ? [{
		stage: stages[i], agent: role === "lead" ? "lead" : role + i, role, assigned: role !== "lead",
		work: "candidate", finish: "candidate", elapsedMs: 5, exit: 0, ok: true, prompt: "role" + i,
		uncached: 7, usage: { inputTokens: 9, cachedInputTokens: 2, outputTokens: 3 },
	}] : []);
	return {
		task: "example", input: "seed", grader: "suite", prompt: "brief", model: "model", effort: "low",
		mode, sessions, required: sessions.filter(s => s.assigned).map(({ stage, role }) => ({ stage, role })),
		status: "done", elapsedMs: 35, costUsd: null, revision: "candidate",
		phases: stages.map(stage => ({ stage, elapsedMs: 7, ok: true })),
		checks: { baseline: 2, passed: 2, full: true, isolated: true, delivered: "candidate" },
	};
}
const matrix = () => ["solo", "auto", "team"].map(sample);

test("[adaptive-delivery] Completed mode runs record comparable prompts, roles, acceptance, and costs", () => {
	const rows = matrix();
	rows[1].costUsd = 0.25;
	const { attempts, totals } = report(rows);
	assert.ok(attempts.every(row => row.accepted && row.comparable));
	assert.equal(totals[1].costPerAcceptedUsd, 0.25);
	assert.equal(totals[0].costPerAcceptedUsd, null);
	assert.deepEqual(totals.map(row => row.uncached), [14, 21, 28]);
	assert.equal(totals[2].cached, 8);
	assert.equal(totals[2].output, 12);
	assert.equal(attempts[2].sessions[3].role, "qa");
	for (const key of ["input", "grader", "prompt", "model", "effort"]) {
		const changed = matrix();
		changed[1][key] = "different";
		assert.ok(report(changed).attempts.every(r => !r.comparable && !r.accepted));
	}
});

test("[adaptive-delivery] Incomplete or failed mode runs cannot count as accepted", () => {
	for (const mutate of [
		r => { r.status = "failed"; r.reason = "verify"; }, r => { r.status = "incomplete"; },
		r => { r.checks.delivered = "other"; }, r => { r.checks.full = false; },
		r => { r.checks.isolated = false; }, r => { r.checks.passed = 1; }, r => r.phases.pop(),
		r => { delete r.sessions[0].finish; }, r => { r.sessions[3].work = "old"; },
		r => { r.sessions.pop(); r.required.pop(); }, r => { r.sessions[0].exit = 1; },
	]) {
		const rows = matrix();
		mutate(rows[2]);
		const result = report(rows);
		assert.equal(result.totals[2].accepted, 0);
		assert.ok(result.attempts[2].reason);
	}
	const rows = matrix();
	rows[0].costUsd = 0.25;
	rows.push({ ...rows[0], status: "failed", reason: "timeout", costUsd: 0.10 });
	const { attempts, totals } = report(rows);
	assert.equal(attempts[3].reason, "timeout");
	assert.equal(totals[0].attempts, 2);
	assert.equal(totals[0].accepted, 1);
	assert.equal(totals[0].costPerAcceptedUsd, 0.35);
});
