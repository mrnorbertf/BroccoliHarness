import assert from "node:assert/strict";
import { test } from "node:test";
import { productOutcomes } from "../scripts/product-outcomes.mjs";

const arms = ["plain", "solo", "auto", "team"];
const pass = { candidate: "fix", status: "pass" };
const attempt = id => ({
    id, candidate: "fix", elapsedSeconds: 10, developerSeconds: 2,
    usage: [{ model: "gpt-6.3-astra", input: 1_000_000, cached: 500_000, output: 0 }],
    evidence: { heldOut: pass, review: pass, ci: pass },
});
const cohort = (task = "pilot") => arms.map(arm => ({
    task, repetition: 1, arm, source: "source", brief: "brief", protocol: "protocol",
    workflow: arm === "plain" ? null : "verified", attempts: [attempt(task + "-" + arm)],
}));

test("[product-outcomes] Accept a matched candidate only with complete independent evidence", () => {
    const rows = cohort();
    rows[1].attempts[0].evidence.ci = null;
    rows[2].attempts[0].evidence.review = { ...pass, candidate: "stale" };
    rows[3].attempts[0].evidence = { heldOut: { ...pass, status: "fail" }, review: null, ci: null };
    const [result] = productOutcomes(rows).cases;
    assert.deepEqual(result.arms.map(arm => arm.outcome), ["accepted", "incomplete", "incomplete", "rejected"]);
    assert.equal(result.arms[1].workflow, "verified");
});

test("[product-outcomes] Reject invalid or unmatched comparison runs", () => {
    for (const mutate of [
        rows => rows.pop(),
        rows => rows.push(rows[0]),
        rows => { rows[3].arm = "other"; },
        rows => { rows[3].source = "other"; },
        rows => { rows[3].protocol = "other"; },
        rows => { rows[3].attempts[0].id = rows[0].attempts[0].id; },
        rows => { rows[3].attempts[0].developerSeconds = -1; },
        rows => { rows[3].attempts[0].usage[0].cached = 1_000_001; },
        rows => { rows[3].attempts[0].evidence.ci = { ...pass, status: "maybe" }; },
        rows => { rows[3].attempts[0].evidence.ci = undefined; },
    ]) {
        const bad = cohort("bad");
        mutate(bad);
        const result = productOutcomes([...bad, ...cohort("good")]);
        assert.deepEqual(result.cases.map(row => row.task), ["good"]);
        assert.equal(result.excluded.length, 1);
    }
    assert.throws(() => productOutcomes([null]), /identity/i);
});

test("[product-outcomes] Report cost and elapsed time per accepted result", () => {
    const first = cohort("first");
    const second = cohort("second");
    first[0].attempts.unshift({
        ...attempt("retry"), candidate: null, evidence: { heldOut: null, review: null, ci: null },
    });
    second[0].attempts[0].evidence.review = null;
    first[1].attempts[0].usage = null;
    first[2].attempts[0].elapsedSeconds = null;
    for (const row of [first[3], second[3]]) row.attempts[0].evidence.ci = null;

    const [plain, solo, auto, team] = productOutcomes([...first, ...second]).arms;
    assert.equal(plain.attempts, 3);
    assert.equal(plain.accepted, 1);
    assert.equal(plain.elapsedSecondsPerAccepted, 30);
    assert.equal(plain.estimatedCreditsPerAccepted, 315);
    assert.equal(plain.developerSeconds, 6);
    assert.equal(solo.estimatedCreditsPerAccepted, null);
    assert.equal(auto.elapsedSecondsPerAccepted, null);
    assert.equal(team.estimatedCreditsPerAccepted, null);
    assert.equal(team.elapsedSecondsPerAccepted, null);
});
