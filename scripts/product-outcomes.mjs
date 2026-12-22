import { readFileSync } from "node:fs";

const arms = ["plain", "solo", "auto", "team"];
const gates = ["heldOut", "review", "ci"];
const matches = ["source", "brief", "protocol"];
// Local estimate basis shared with the historical cost comparison.
const rates = {
    "gpt-6.3-astra": { uncached: 200, cached: 10, output: 1000 },
    "gpt-6.2-sol": { uncached: 50, cached: 2.5, output: 250 },
};
const object = value => value !== null && typeof value === "object" && !Array.isArray(value);
const label = value => typeof value === "string" && value.trim().length > 0;
const count = value => Number.isSafeInteger(value) && value >= 0;
const duration = value => value === null || (Number.isFinite(value) && value >= 0);

function validEvidence(evidence) {
    return evidence === null || (object(evidence) && label(evidence.candidate) &&
        ["pass", "fail"].includes(evidence.status));
}

function validAttempt(attempt) {
    if (!object(attempt) || !label(attempt.id) || !(attempt.candidate === null || label(attempt.candidate)) ||
        !duration(attempt.elapsedSeconds) || !duration(attempt.developerSeconds) ||
        !object(attempt.evidence) || !gates.every(gate => validEvidence(attempt.evidence[gate]))) return false;
    return attempt.usage === null || (Array.isArray(attempt.usage) && attempt.usage.length > 0 &&
        attempt.usage.every(item => object(item) && label(item.model) && count(item.input) &&
            count(item.cached) && item.cached <= item.input && count(item.output)));
}

function validRun(row) {
    return arms.includes(row.arm) && matches.every(field => label(row[field])) &&
        (row.workflow === null || (row.arm !== "plain" && label(row.workflow))) &&
        Array.isArray(row.attempts) && row.attempts.length > 0 && row.attempts.every(validAttempt);
}

function sum(values) {
    if (!values.length || values.includes(null)) return null;
    const result = values.reduce((total, value) => total + value, 0);
    return Number.isFinite(result) ? result : null;
}

function measureUsage(usage) {
    if (usage === null) return { uncached: null, cached: null, output: null, estimatedCredits: null };
    return {
        uncached: sum(usage.map(item => item.input - item.cached)),
        cached: sum(usage.map(item => item.cached)),
        output: sum(usage.map(item => item.output)),
        estimatedCredits: sum(usage.map(item => {
            if (!Object.hasOwn(rates, item.model)) return null;
            const rate = rates[item.model];
            return ((item.input - item.cached) * rate.uncached + item.cached * rate.cached +
                item.output * rate.output) / 1_000_000;
        })),
    };
}

function outcome(attempt) {
    const statuses = gates.map(gate => {
        const receipt = attempt.evidence[gate];
        return receipt?.candidate === attempt.candidate ? receipt.status : null;
    });
    if (statuses.includes("fail")) return "rejected";
    return statuses.every(status => status === "pass") ? "accepted" : "incomplete";
}

function effortTotals(items) {
    const fields = ["elapsedSeconds", "developerSeconds", "uncached", "cached", "output", "estimatedCredits"];
    return Object.fromEntries(fields.map(field => [field, sum(items.map(item => item[field]))]));
}

function armResult(row) {
    const measurements = row.attempts.map(attempt => ({ ...attempt, ...measureUsage(attempt.usage) }));
    return {
        arm: row.arm, workflow: row.workflow, outcome: outcome(row.attempts.at(-1)),
        attempts: row.attempts.length, ...effortTotals(measurements),
    };
}

function totals(arm, results) {
    const selected = results.flatMap(row => row.arms.filter(result => result.arm === arm));
    const outcomes = status => selected.filter(result => result.outcome === status).length;
    const accepted = outcomes("accepted");
    const effort = effortTotals(selected);
    return {
        arm, accepted, rejected: outcomes("rejected"), incomplete: outcomes("incomplete"),
        attempts: selected.reduce((total, result) => total + result.attempts, 0), ...effort,
        elapsedSecondsPerAccepted: accepted && effort.elapsedSeconds !== null ? effort.elapsedSeconds / accepted : null,
        estimatedCreditsPerAccepted: accepted && effort.estimatedCredits !== null ? effort.estimatedCredits / accepted : null,
    };
}

export function productOutcomes(rows) {
    if (!Array.isArray(rows) || !rows.length) throw Error("Expected a nonempty array of comparison runs");
    const groups = new Map();
    const attempts = new Map();
    for (const row of rows) {
        if (!object(row) || !label(row.task) || !count(row.repetition) || row.repetition === 0)
            throw Error("Invalid comparison identity");
        const key = JSON.stringify([row.task, row.repetition]);
        if (!groups.has(key)) groups.set(key, {
            task: row.task, repetition: row.repetition, runs: new Map(), problems: new Set(),
        });
        const group = groups.get(key);
        if (!validRun(row)) group.problems.add("invalid run");
        else if (group.runs.has(row.arm)) group.problems.add("duplicate arm");
        else group.runs.set(row.arm, row);

        if (Array.isArray(row.attempts)) {
            for (const attempt of row.attempts) {
                if (!label(attempt?.id)) continue;
                if (attempts.has(attempt.id)) {
                    attempts.get(attempt.id).problems.add("duplicate attempt ID");
                    group.problems.add("duplicate attempt ID");
                } else {
                    attempts.set(attempt.id, group);
                }
            }
        }
    }
    const cases = [];
    const excluded = [];
    for (const { task, repetition, runs, problems } of groups.values()) {
        const plain = runs.get("plain");
        if (runs.size !== arms.length) problems.add("incomplete arm set");
        else if ([...runs.values()].some(row => matches.some(field => row[field] !== plain[field])))
            problems.add("unmatched inputs");
        if (problems.size) excluded.push({ task, repetition, reasons: [...problems] });
        else cases.push({ task, repetition, arms: arms.map(arm => armResult(runs.get(arm))) });
    }
    return {
        creditsPerMillionTokensByModel: rates, billedCostUsd: null,
        cases, excluded, arms: arms.map(arm => totals(arm, cases)),
    };
}

if (import.meta.main) {
    try {
        const report = productOutcomes(JSON.parse(readFileSync(0, "utf8")));
        console.log(JSON.stringify(report, null, 2));
        if (report.excluded.length) process.exitCode = 1;
    } catch {
        console.error("Invalid product outcomes input");
        process.exitCode = 1;
    }
}
