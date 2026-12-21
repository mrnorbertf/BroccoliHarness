import assert from "node:assert/strict";
import { test } from "node:test";
import { report, verdict } from "../scripts/mode-evals.mjs";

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

test("Preparation and unmatched trials stay visible outside matched totals", () => {
	const rows = matrix();
	const unmatched = { ...rows[0], input: "other", costUsd: 99 };
	const result = report([...rows, unmatched]);
	assert.equal(result.attempts.length, 4);
	assert.equal(result.totals[0].elapsedMs, 35);
	assert.equal(result.totals[0].uncached, 14);
	for (const status of ["prepared", "incomplete"]) {
		const prepared = { ...rows[2], status, phases: [], sessions: [] };
		assert.ok(report([...rows.slice(0, 2), prepared]).totals.every(t => !t.attempts));
	}
});

test("Compact Solo records the red baseline at implementation", () => {
	const rows = matrix();
	const solo = rows[0];
	solo.entry = "implement";
	solo.phases.splice(0, 2);
	solo.sessions.shift();
	assert.ok(report(rows).attempts[0].accepted);
	delete solo.checks.baseline;
	assert.ok(!report(rows).attempts[0].accepted);
});

test("Reviewer must be independent, with the same candidate from work to finish", () => {
	const rows = matrix();
	const team = rows[2];
	const reviewer = { ...team.sessions.at(-1), role: "reviewer", agent: "reviewer" };
	team.sessions.push(reviewer);
	team.required.push({ role: "reviewer", stage: "verify" });
	assert.ok(report(rows).attempts[2].accepted);
	for (const agent of ["lead", team.sessions[2].agent, team.sessions[3].agent]) {
		reviewer.agent = agent;
		assert.ok(!report(rows).attempts[2].accepted);
	}
	assert.equal(verdict("verify", "BLOCKED details"), "declined");
	assert.equal(verdict("verify", "No verdict"), "format");
	assert.equal(verdict("verify", "APPROVED details"), null);
});

test("Missing and inconsistent token counts remain unavailable without changing delivery", () => {
	for (const usage of [null, { inputTokens: 9, cachedInputTokens: 10 },
		{ inputTokens: 10, cachedInputTokens: 2, outputTokens: 1.5 }]) {
		const rows = matrix();
		rows[0].sessions[0].usage = usage;
		const { totals, attempts } = report(rows);
		assert.ok(attempts[0].accepted);
		assert.equal(totals[0].uncached, null);
		assert.equal(totals[0].cached, null);
		assert.equal(totals[0].output, null);
	}
});
