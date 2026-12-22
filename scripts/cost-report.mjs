import { readFileSync } from "node:fs";
import { report, validSessionModels } from "./mode-evals.mjs";

const modes = ["plain", "solo", "auto", "team"];
const stages = ["diagnose", "design", "implement", "verify", "deliver"];
const roles = ["lead", "analyst", "architect", "implementer", "qa", "reviewer", "release", "explorer", "contract"];
const identity = ["task", "input", "prompt", "grader", "model", "effort"];
const executionModel = "gpt-6.3-astra";
const planningModel = "gpt-6.2-sol";
const modelRates = {
    [executionModel]: { uncached: 200, cached: 10, output: 1000 },
    [planningModel]: { uncached: 50, cached: 2.5, output: 250 },
};
const rates = modelRates[executionModel];
const tokenFields = Object.keys(rates);
const effortFields = ["sessions", "supersededSessions", "sessionMs", ...tokenFields];
const nonempty = value => typeof value === "string" && value.trim().length > 0;
const token = value => Number.isSafeInteger(value) && value >= 0;
const positiveCount = value => Number.isSafeInteger(value) && value > 0;
const sum = values => values.length && values.every(value => Number.isFinite(value) && value >= 0)
    ? values.reduce((total, value) => total + value, 0) : null;

function countUsage(session) {
    const { inputTokens, cachedInputTokens, outputTokens } = session?.usage ?? {};
    const validInput = token(inputTokens) && token(cachedInputTokens) && cachedInputTokens <= inputTokens &&
        (session.uncached == null || session.uncached === inputTokens - cachedInputTokens);
    return {
        uncached: validInput ? inputTokens - cachedInputTokens : null,
        cached: validInput ? cachedInputTokens : null,
        output: token(outputTokens) ? outputTokens : null,
    };
}

function estimateCredits(usage, rates) {
    const units = sum(tokenFields.map(field => usage[field] === null ? null : usage[field] * rates[field]));
    return units === null ? null : units / 1_000_000;
}

function sessionEffort(session, mode, superseded) {
    const stage = stages.includes(session?.stage) ? session.stage : "unknown";
    const role = mode === "plain" ? "plain" : roles.includes(session?.role) ? session.role : "unknown";
    const usage = countUsage(session);
    const model = session?.model ?? executionModel;
    return {
        stage, role, sessions: 1, supersededSessions: Number(superseded),
        sessionMs: session?.elapsedMs, ...usage, model, estimatedCredits: estimateCredits(usage, modelRates[model]),
    };
}

function groupEffort(efforts, mixed) {
    const groups = new Map();
    for (const effort of efforts) {
        const key = effort.stage + "/" + effort.role;
        if (!groups.has(key)) groups.set(key, []);
        groups.get(key).push(effort);
    }
    return [...groups.keys()].sort().map(key => {
        const group = groups.get(key);
        const { stage, role, model } = group[0];
        const measurements = Object.fromEntries(effortFields.map(field => [field, sum(group.map(item => item[field]))]));
        const estimatedCredits = mixed
            ? sum(group.map(item => item.estimatedCredits)) : estimateCredits(measurements, rates);
        return { stage, role, ...(mixed ? { model } : {}), ...measurements, estimatedCredits };
    });
}

function armMetrics(row, delivered, mixed) {
    const failed = row.recovery?.failed?.sessions;
    const hasSessions = Array.isArray(row.sessions) && (!row.recovery || Array.isArray(failed));
    const effort = hasSessions ? [
        ...row.sessions.map(session => sessionEffort(session, row.mode, false)),
        ...(failed ?? []).map(session => sessionEffort(session, row.mode, true)),
    ] : null;
    const baseline = row.checks?.baseline;
    const validCheck = row.mode === "plain" ? row.status === "done" : row.reason !== "verify-boundary";
    return {
        mode: row.mode,
        primaryAccepted: Number(validCheck && positiveCount(baseline) && row.checks.passed === baseline),
        workflowDelivered: row.mode === "plain" ? null : Number(delivered),
        elapsedMs: sum([row.elapsedMs]),
        sessions: effort?.length ?? null,
        uncached: sum(effort?.map(item => item.uncached) ?? []),
        cached: sum(effort?.map(item => item.cached) ?? []),
        output: sum(effort?.map(item => item.output) ?? []),
        estimatedCredits: sum(effort?.map(item => item.estimatedCredits) ?? []),
        byStageRole: effort === null ? null : groupEffort(effort, mixed),
    };
}

function totals(mode, arms, mixed) {
    const fields = ["primaryAccepted", "workflowDelivered", "elapsedMs", "sessions", ...tokenFields];
    const result = Object.fromEntries(fields.map(field => [field, sum(arms.map(arm => arm[field]))]));
    const estimatedCredits = mixed
        ? sum(arms.map(arm => arm.estimatedCredits)) : estimateCredits(result, rates);
    const costPer = count => estimatedCredits !== null && count > 0 ? estimatedCredits / count : null;
    return {
        mode, attempts: arms.length, ...result, estimatedCredits,
        estimatedCreditsPerPrimaryAccepted: costPer(result.primaryAccepted),
        estimatedCreditsPerWorkflowDelivered: costPer(result.workflowDelivered),
        byStageRole: arms.some(arm => arm.byStageRole === null) ? null : groupEffort(arms.flatMap(arm => arm.byStageRole), mixed),
    };
}

export function costReport(rows) {
    if (!rows.length) throw Error("Expected at least one matched case");
    const cases = new Map();
    const mixed = rows.some(row => row && Object.hasOwn(row, "planningModel"));
    for (const row of rows) {
        if (!row || !modes.includes(row.mode) || !identity.every(field => nonempty(row[field])) ||
            row.model !== executionModel || row.effort !== "low" || !["done", "failed"].includes(row.status))
            throw Error("Invalid cost report arm");
        const expectsPlanningModel = mixed && row.mode !== "plain";
        if ((expectsPlanningModel ? row.planningModel !== planningModel : Object.hasOwn(row, "planningModel")) ||
            !validSessionModels(row)) throw Error("Invalid cost report planning controls");
        if (!cases.has(row.task)) cases.set(row.task, new Map());
        const arms = cases.get(row.task);
        if (arms.has(row.mode)) throw Error("Duplicate cost report arm");
        arms.set(row.mode, row);
    }
    const results = [];
    for (const [task, arms] of cases) {
        const plain = arms.get("plain");
        if (arms.size !== modes.length || [...arms.values()].some(row => identity.some(field => row[field] !== plain[field])))
            throw Error("Unmatched cost report arms");
        const baselines = [...arms.values()].map(row => row.checks?.baseline).filter(positiveCount);
        if (new Set(baselines).size > 1) throw Error("Unmatched baseline check counts");
        const workflows = modes.slice(1).map(mode => arms.get(mode));
        if (workflows.some(row => row.criteria !== workflows[0].criteria))
            throw Error("Unmatched workflow criteria");
        const delivery = report(workflows).attempts;
        if (delivery.some(arm => !arm.comparable)) throw Error("Unmatched workflow arms");
        results.push({
            task,
            modes: modes.map((mode, index) => totals(mode, [armMetrics(arms.get(mode), delivery[index - 1]?.accepted, mixed)], mixed)),
        });
    }
    return {
        creditEstimate: mixed
            ? { model: executionModel, planningModel, effort: "low", creditsPerMillionTokensByModel: modelRates }
            : { model: executionModel, effort: "low", creditsPerMillionTokens: rates },
        billedCostUsd: null,
        cases: results,
        modes: modes.map(mode => totals(mode, results.map(result => result.modes.find(arm => arm.mode === mode)), mixed)),
    };
}

if (import.meta.main) {
    try {
        const rows = readFileSync(0, "utf8").split(/\r?\n/).filter(line => line.trim()).map(line => JSON.parse(line));
        console.log(JSON.stringify(costReport(rows), null, 2));
    } catch {
        console.error("Invalid or unmatched cost report input");
        process.exitCode = 1;
    }
}
