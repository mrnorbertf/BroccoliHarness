import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { costReport } from "../scripts/cost-report.mjs";

const usage = { inputTokens: 1_000_000, cachedInputTokens: 500_000, outputTokens: 10_000 };

function arms(task = "test") {
    return ["plain", "solo", "auto", "team"].map(mode => ({
        task, mode, input: "inputs", prompt: "prompt", grader: "grader", model: "gpt-6.3-astra", effort: "low",
        status: "failed", checks: { baseline: 2, passed: 1 }, elapsedMs: 10, sessions: [{ usage }],
        diagnostic: "private details",
    }));
}

test("[accepted-result-cost] Cost includes unsuccessful effort and separates workflow delivery", () => {
    const first = arms();
    const solo = first[1];
    Object.assign(solo, {
        status: "done", entry: "implement", revision: "candidate", required: [],
        phases: ["implement", "verify", "deliver"].map(stage => ({ stage, ok: true, elapsedMs: 2 })),
        sessions: [{ usage, stage: "implement", ok: true, agent: "lead", role: "lead", assigned: false,
            prompt: "arm prompt", exit: 0, elapsedMs: 2 }],
        checks: { baseline: 2, passed: 2, full: true, isolated: true, delivered: "candidate" },
    });
    const auto = first[2];
    auto.checks.passed = 2;
    auto.reason = "verify-qa-declined";
    auto.elapsedMs = 30;
    auto.recovery = { failed: { sessions: [{ usage, diagnostic: "private recovery" }] } };

    const rows = [...first, ...arms("second")];
    const result = costReport(rows);
    const [plain, soloTotal, autoTotal, team] = result.modes;
    assert.equal(plain.workflowDelivered, null);
    assert.equal(plain.estimatedCreditsPerPrimaryAccepted, null);
    assert.equal(soloTotal.workflowDelivered, 1);
    assert.equal(soloTotal.estimatedCreditsPerPrimaryAccepted, 230);
    assert.equal(soloTotal.estimatedCreditsPerWorkflowDelivered, 230);
    assert.equal(autoTotal.primaryAccepted, 1);
    assert.equal(autoTotal.workflowDelivered, 0);
    assert.equal(autoTotal.estimatedCreditsPerWorkflowDelivered, null);
    assert.equal(autoTotal.elapsedMs, 40);
    assert.equal(autoTotal.sessions, 3);
    assert.equal(autoTotal.uncached, 1_500_000);
    assert.equal(autoTotal.cached, 1_500_000);
    assert.equal(autoTotal.output, 30_000);
    assert.equal(autoTotal.estimatedCreditsPerPrimaryAccepted, 345);
    assert.equal(result.cases[0].modes[2].elapsedMs, 30);
    assert.equal(team.estimatedCredits, 230);
    assert.equal(result.billedCostUsd, null);
    assert.ok(!JSON.stringify(result).includes("private"));
    const cli = spawnSync(process.execPath, ["scripts/cost-report.mjs"], {
        input: rows.map(row => JSON.stringify(row)).join("\n"), encoding: "utf8",
    });
    assert.equal(cli.status, 0, cli.stderr);
    assert.deepEqual(JSON.parse(cli.stdout), result);
});

test("[accepted-result-cost] Rejects unmatched or duplicated arms and preserves missing usage", () => {
    const rows = arms();
    assert.throws(() => costReport(rows.slice(1)), /Unmatched/);
    assert.throws(() => costReport([...rows, rows[0]]), /Duplicate/);
    for (const field of ["input", "prompt", "grader"]) {
        assert.throws(() => costReport([{ ...rows[0], [field]: "different" }, ...rows.slice(1)]), /Unmatched/);
    }
    assert.throws(() => costReport([{ ...rows[0], effort: "high" }, ...rows.slice(1)]), /Invalid/);
    assert.throws(() => costReport([...rows.slice(0, 3), { ...rows[3], criteria: "different" }]), /criteria/);
    rows[2].checks.passed = 2;
    rows[2].recovery = { failed: { sessions: [{}] } };
    const auto = costReport(rows).modes[2];
    assert.equal(auto.primaryAccepted, 1);
    assert.equal(auto.sessions, 2);
    assert.equal(auto.uncached, null);
    assert.equal(auto.cached, null);
    assert.equal(auto.output, null);
    assert.equal(auto.estimatedCredits, null);
    assert.equal(auto.estimatedCreditsPerPrimaryAccepted, null);
});

test("[accepted-result-cost] Requires valid primary checks and consistent positive baseline counts", () => {
    const rows = arms();
    for (const row of rows) row.checks.passed = 2;
    rows[1].reason = "verify-boundary";
    rows[2].reason = "verify-qa-declined";
    rows[3].reason = "verify-contract-declined";
    assert.deepEqual(costReport(rows).modes.map(mode => mode.primaryAccepted), [0, 0, 1, 1]);
    rows[0].status = "done";
    assert.equal(costReport(rows).modes[0].primaryAccepted, 1);
    rows[0].checks.baseline = 3;
    assert.throws(() => costReport(rows), /Unmatched baseline check counts/);
    rows[0].checks.baseline = 0;
    assert.equal(costReport(rows).modes[0].primaryAccepted, 0);
});

test("[team-stage-cost] Stage costs include superseded and declined sessions once", () => {
    const rows = arms();
    rows[0].sessions = [{ stage: "implement", usage, elapsedMs: 5 }];
    rows[3].elapsedMs = 40;
    rows[3].sessions = [
        { stage: "verify", role: "qa", ok: true, usage, elapsedMs: 8 },
        { stage: "verify", role: "reviewer", ok: false, usage: { ...usage, outputTokens: null } },
        { stage: "private stage", role: "private role", prompt: "hidden verdict", usage, elapsedMs: 7 },
    ];
    rows[3].recovery = { failed: { sessions: [
        { stage: "verify", role: "qa", ok: false, usage, elapsedMs: 9 },
        { stage: "implement", role: "implementer", ok: true, usage, elapsedMs: 6 },
    ] } };
    const result = costReport(rows);
    const [plain, , , team] = result.cases[0].modes;
    assert.equal(team.sessions, 5);
    assert.equal(team.elapsedMs, 40);
    assert.deepEqual(plain.byStageRole, [
        { stage: "implement", role: "plain", sessions: 1, supersededSessions: 0, sessionMs: 5,
            uncached: 500_000, cached: 500_000, output: 10_000, estimatedCredits: 115 },
    ]);
    assert.deepEqual(team.byStageRole, [
        { stage: "implement", role: "implementer", sessions: 1, supersededSessions: 1, sessionMs: 6,
            uncached: 500_000, cached: 500_000, output: 10_000, estimatedCredits: 115 },
        { stage: "unknown", role: "unknown", sessions: 1, supersededSessions: 0, sessionMs: 7,
            uncached: 500_000, cached: 500_000, output: 10_000, estimatedCredits: 115 },
        { stage: "verify", role: "qa", sessions: 2, supersededSessions: 1, sessionMs: 17,
            uncached: 1_000_000, cached: 1_000_000, output: 20_000, estimatedCredits: 230 },
        { stage: "verify", role: "reviewer", sessions: 1, supersededSessions: 0, sessionMs: null,
            uncached: 500_000, cached: 500_000, output: null, estimatedCredits: null },
    ]);
    assert.deepEqual(result.modes[3].byStageRole, team.byStageRole);
    assert.doesNotMatch(JSON.stringify(result), /private|hidden verdict/);
});

const astra = "gpt-6.3-astra";
const sol = "gpt-6.2-sol";

function mixedArms(task) {
    const rows = arms(task);
    for (const row of rows.slice(1)) {
        Object.assign(row, { planningModel: sol, criteria: "criteria", teamPrecheck: true });
        row.sessions = [
            { stage: "design", role: "architect", model: sol, usage, elapsedMs: 2 },
            { stage: "implement", role: "implementer", model: astra, usage, elapsedMs: 3 },
        ];
    }
    return rows;
}

test("[diagnosis-design-cost] Mixed planning costs count each session at its own rate", () => {
    const rows = mixedArms();
    const solo = rows[1];
    Object.assign(solo, {
        status: "done", entry: "design", revision: "candidate", required: [],
        phases: ["diagnose", "design", "implement", "verify", "deliver"].map(stage => ({ stage, ok: true, elapsedMs: 2 })),
        sessions: solo.sessions.map(session => ({
            ...session, ok: true, agent: "lead", role: "lead", assigned: false, prompt: "arm prompt", exit: 0,
        })),
        checks: { baseline: 2, passed: 2, full: true, isolated: true, delivered: "candidate" },
    });
    const auto = rows[2];
    auto.recovery = { failed: { sessions: [
        { stage: "diagnose", role: "lead", model: sol, usage, elapsedMs: 1 },
        { stage: "implement", role: "implementer", model: astra, usage, elapsedMs: 3 },
    ] } };
    const result = costReport([...rows, ...mixedArms("second")]);
    const [plain, soloTrial, autoTrial] = result.cases[0].modes;
    assert.equal(plain.estimatedCredits, 115);
    assert.equal(soloTrial.estimatedCredits, 143.75);
    assert.equal(autoTrial.estimatedCredits, 287.5);
    assert.equal(soloTrial.estimatedCreditsPerPrimaryAccepted, 143.75);
    assert.equal(soloTrial.estimatedCreditsPerWorkflowDelivered, 143.75);
    assert.equal(result.modes[1].estimatedCreditsPerPrimaryAccepted, 287.5);
    assert.equal(result.modes[1].estimatedCreditsPerWorkflowDelivered, 287.5);
    assert.equal(result.modes[2].estimatedCreditsPerPrimaryAccepted, null);
    assert.deepEqual(result.creditEstimate.creditsPerMillionTokensByModel, {
        [astra]: { uncached: 200, cached: 10, output: 1000 },
        [sol]: { uncached: 50, cached: 2.5, output: 250 },
    });
    assert.deepEqual(autoTrial.byStageRole.map(group =>
        [group.stage, group.model, group.supersededSessions, group.estimatedCredits]), [
        ["design", sol, 0, 28.75],
        ["diagnose", sol, 1, 28.75],
        ["implement", astra, 1, 230],
    ]);
    auto.checks.passed = 2;
    auto.recovery.failed.sessions[0].usage = {};
    const unknown = costReport(rows).modes[2];
    assert.equal(unknown.estimatedCredits, null);
    assert.equal(unknown.estimatedCreditsPerPrimaryAccepted, null);
    assert.equal(unknown.byStageRole.find(group => group.stage === "implement").estimatedCredits, 230);
});

test("[diagnosis-design-cost] Mixed reports reject incomplete controls and mislabeled sessions", () => {
    for (const mutate of [
        rows => { rows[0].planningModel = sol; },
        rows => { delete rows[3].planningModel; },
        rows => { rows[3].planningModel = astra; },
        rows => { rows[0].sessions[0].model = sol; },
        rows => { rows[1].sessions[0].model = astra; },
        rows => { rows[1].sessions[1].model = sol; },
        rows => { delete rows[1].sessions[0].model; },
        rows => { rows[1].recovery = { failed: { sessions: [{ stage: "diagnose", model: astra, usage }] } }; },
        rows => { rows.push(...arms("legacy")); },
    ]) {
        const rows = mixedArms();
        mutate(rows);
        assert.throws(() => costReport(rows), /Invalid cost report planning controls/);
    }
});
