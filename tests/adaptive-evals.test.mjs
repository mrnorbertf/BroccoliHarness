import assert from "node:assert/strict";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { plan } from "../.agents/scripts/plan.mjs";
import { library, smoke, trials } from "./pilot/inputs.mjs";
import { scale } from "./pilot/scale.mjs";

const models = ["gpt-6.2-sol", "gpt-6.3-astra"];
const cases = [
	{ id: "lookup", brief: trials.lookup, files: ["library.mjs"], mode: "solo", risk: "low", gates: ["behavior"] },
	{ id: "medium", brief: scale.medium, files: ["library.mjs", "tests/import.test.mjs"], mode: "auto", risk: "medium", gates: ["behavior"] },
	{ id: "complex", brief: scale.complex, files: ["library.mjs", "tests/store.test.mjs"], mode: "team", risk: "high", gates: ["behavior", "concurrency", "reviewer"] },
];

function fixture(t) {
	const root = mkdtempSync(join(tmpdir(), "adaptive-evals-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	for (const path of [".agents/workflows", ".agents/stages", ".codex/agents"])
		cpSync(path, join(root, path), { recursive: true });
	writeFileSync(join(root, "library.mjs"), library);
	mkdirSync(join(root, "tests"));
	writeFileSync(join(root, "tests/smoke.test.mjs"), smoke);
	return root;
}

test("[adaptive-workflows] Compare pilot decisions across modes and slot limits", t => {
	const root = fixture(t);
	for (const { id, brief, files, mode, risk, gates } of cases) {
		const input = { root, id, goal: brief.request, route: brief.route, files, models };
		for (const maxAgents of [1, 3]) {
			for (const explicit of [undefined, "solo", "auto", "team"]) {
				const result = plan({ ...input, mode: explicit, maxAgents });
				const label = `${id}, ${explicit ?? "automatic"}, ${maxAgents} slots`;
				assert.equal(result.mode, explicit ?? (maxAgents === 1 ? "solo" : mode), label);
				assert.equal(result.risk, risk, label);
				assert.deepEqual([...result.gates].sort(), gates, label);
				assert.equal(result.stages[0] === "implement", id === "lookup" && result.mode === "solo", label);
				assert.equal(result.blockers.includes("Team needs a specialist slot."), maxAgents === 1 && explicit === "team", label);
				if (risk === "high") {
					assert.ok(result.agents.some(agent => agent.role === "reviewer" && agent.stage === "verify"), label);
					assert.equal(result.reasons.includes("Arrange independent external review before verification."),
						maxAgents === 1 || result.mode === "solo", label);
				}
			}
		}
	}
});

test("[adaptive-workflows] Keep pilot gates when routing to available models", t => {
	const root = fixture(t);
	for (const { id, brief, files, gates } of cases) {
		const input = { root, id, goal: brief.request, route: brief.route, files, mode: "solo" };
		const automatic = plan({ ...input, models });
		assert.equal(automatic.agents[0].model, id === "complex" ? models[1] : models[0]);
		const cheaper = plan({ ...input, models: [models[0]] });
		assert.ok(cheaper.agents.every(agent => agent.model === models[0]));
		assert.deepEqual([...cheaper.gates].sort(), gates);
		if (id === "complex") assert.ok(cheaper.reasons.some(reason => reason.includes("confirm")));
		const explicitCheaper = plan({ ...input, models, model: models[0], effort: "low" });
		assert.ok(explicitCheaper.agents.every(agent => agent.model === models[0] && agent.effort === "low"));
		assert.deepEqual([...explicitCheaper.gates].sort(), gates);
		const unavailable = plan({ ...input, models: [models[0]], model: models[1], effort: "low" });
		assert.ok(unavailable.blockers.includes("Requested model unavailable."));
		assert.deepEqual([...unavailable.gates].sort(), gates);
	}
});
