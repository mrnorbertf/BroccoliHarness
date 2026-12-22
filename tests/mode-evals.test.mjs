import assert from "node:assert/strict";
import { test } from "node:test";
import { correction, diagnostic, failureId, report, retryContext, verdict } from "../scripts/mode-evals.mjs";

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

function qaDecline() {
	const row = sample("team");
	row.entry = "diagnose";
	row.status = "failed";
	row.reason = "verify-qa-declined";
	row.phases.pop();
	row.phases.at(-1).ok = false;
	delete row.revision;
	delete row.checks.delivered;
	delete row.checks.full;
	delete row.checks.isolated;
	row.sessions.at(-1).ok = false;
	row.diagnostic = diagnostic("BLOCKED reset stale-state");
	row.failureId = failureId(row);
	return row;
}

test("[qa-failure-diagnostics] Capture a private QA failure diagnostic", () => {
	const row = qaDecline();
	assert.deepEqual(row.diagnostic, { check: "reset", cause: "stale-state" });
	for (const [note, expected] of [
		["BLOCKED reset", { check: "reset", cause: null }],
		["BLOCKED reset /private/raw.log", { check: "reset", cause: null }],
		["BLOCKED unknown stale-state", { check: null, cause: "stale-state" }],
		["BLOCKED", { check: null, cause: null }],
	]) {
		assert.deepEqual(diagnostic(note), expected);
		assert.equal(verdict("verify", note), "declined");
	}
	const { attempts } = report([...matrix().slice(0, 2), row]);
	assert.equal(attempts[2].reason, "verify-qa-declined");
	assert.equal(attempts[2].accepted, false);
	assert.ok(!Object.hasOwn(attempts[2], "diagnostic"));
	assert.ok(!JSON.stringify(attempts).includes("stale-state"));
});

test("[qa-failure-diagnostics] Retry the reported QA objection on a fresh candidate", () => {
	const row = qaDecline();
	const current = { ...sample("team"), entry: "diagnose" };
	const retry = retryContext(row, current);
	assert.equal(retry.id, row.failureId);
	const implementer = current.sessions[2];
	const qa = current.sessions[3];
	const reviewer = { ...qa, role: "reviewer" };
	assert.match(correction(implementer, retry), /reset/i);
	assert.notEqual(correction(implementer, retry), correction(qa, retry));
	assert.match(correction(qa, retry), /reset/i);
	assert.doesNotMatch(correction(qa, retry), /stale-state|declined|BLOCKED/i);
	for (const record of [...current.sessions.slice(0, 2), reviewer]) {
		assert.equal(correction(record, retry), "");
	}
	assert.equal(verdict("verify", "APPROVED", qa, retry), "format");
	assert.equal(verdict("verify", "APPROVED keyboard", qa, retry), "format");
	assert.equal(verdict("verify", "BLOCKED reset stale-state", qa, retry), "declined");
	assert.equal(verdict("verify", "APPROVED reset", qa, retry), null);
	assert.equal(verdict("verify", "APPROVED", reviewer, retry), null);

	current.retryOf = retry.id;
	current.recheck = retry.check;
	qa.rechecked = retry.check;
	const result = () => report([...matrix().slice(0, 2), row, current]).attempts.at(-1);
	assert.equal(result().retryOf, row.failureId);
	const accepted = result();
	assert.ok(accepted.accepted);
	assert.doesNotMatch(JSON.stringify(accepted), /reset|stale-state/);
	assert.equal(current.recheck, "reset");
	assert.equal(qa.rechecked, "reset");
	assert.ok(!report([...matrix(), current]).attempts.at(-1).accepted);
	current.retryOf = "0".repeat(64);
	assert.ok(!result().accepted);
	current.retryOf = retry.id;
	delete qa.rechecked;
	assert.ok(!result().accepted);
	qa.rechecked = retry.check;
	qa.finish = "previous-candidate";
	assert.ok(!result().accepted);
});

test("[qa-failure-diagnostics] Reject stale retry controls and preserve existing replay reports", () => {
	const row = qaDecline();
	const current = { ...sample("team"), entry: "diagnose" };
	for (const key of ["task", "mode", "input", "prompt", "grader", "model", "effort", "entry"]) {
		assert.throws(() => retryContext(row, { ...current, [key]: "different" }), undefined, key);
	}
	assert.throws(() => retryContext(row, { ...current, required: current.required.slice(0, -1) }));
	assert.throws(() => retryContext({ ...row, failureId: "other" }, current));
	assert.throws(() => retryContext({ ...row, reason: "verify-reviewer-declined" }, current));
	const legacy = { ...row };
	delete legacy.diagnostic;
	delete legacy.failureId;
	assert.throws(() => retryContext(legacy, current));
	const noCause = { ...row, diagnostic: { check: "reset", cause: null } };
	noCause.failureId = failureId(noCause);
	assert.equal(retryContext(noCause, current).cause, null);
	const noCheck = { ...row, diagnostic: { check: null, cause: "stale-state" } };
	noCheck.failureId = failureId(noCheck);
	assert.throws(() => retryContext(noCheck, current));
	const controls = ["cards", "receipt", "workout"].flatMap(task => matrix().map(r => ({ ...r, task })));
	controls[8] = { ...legacy, task: "workout" };
	const { attempts, totals } = report(controls);
	assert.equal(attempts.length, 9);
	assert.ok(attempts.every(r => r.comparable));
	assert.equal(attempts[8].reason, "verify-qa-declined");
	assert.deepEqual(totals.map(r => [r.attempts, r.accepted]), [[3, 3], [3, 3], [3, 2]]);
});

test("[qa-failure-diagnostics] A retry cannot supply a missing first attempt", () => {
	const controls = matrix().slice(0, 2);
	const orphan = { ...sample("team"), retryOf: "0".repeat(64), recheck: "reset" };
	orphan.sessions.at(-1).rechecked = "reset";
	const rejected = { ...sample("team"), status: "failed", reason: "retry-controls", sessions: [], phases: [] };
	const recheckedOnly = { ...sample("team"), sessions: orphan.sessions };
	for (const attempt of [orphan, recheckedOnly, rejected]) {
		const { attempts, totals } = report([...controls, attempt]);
		assert.ok(attempts.every(r => !r.comparable && !r.accepted));
		assert.ok(totals.every(r => r.attempts === 0));
	}
	const complete = report([...controls, qaDecline(), rejected]);
	assert.ok(complete.attempts.slice(0, 3).every(r => r.comparable));
	assert.equal(complete.attempts.at(-1).comparable, false);
	assert.deepEqual(complete.totals.map(r => [r.attempts, r.accepted]), [[1, 1], [1, 1], [1, 0]]);
});
