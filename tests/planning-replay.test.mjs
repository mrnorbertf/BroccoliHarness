import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { diagnosisContext, model, report, validSessionModels } from "../scripts/mode-evals.mjs";
import { runRecovery, withControls } from "./fixtures/mode-recovery.mjs";

const planningModel = "gpt-6.2-sol";

test("[diagnosis-design-cost] Live planning reuses scoped evidence without skipping owners", t => {
	const row = runRecovery(t, { planningModel, teamPrecheck: true, model: `
const assert = require("node:assert/strict");
const stage = prompt.match(/Your only task as \\w+ at (\\w+):/)[1];
const option = name => process.argv[process.argv.indexOf(name) + 1];
assert.equal(option("-m"), ["diagnose", "design"].includes(stage) ? "gpt-6.2-sol" : "gpt-6.3-astra");
assert.equal(option("-s"), stage === "implement" ? "workspace-write" : "read-only");
assert.ok(process.argv.includes('model_reasoning_effort="low"'));
const witness = "counter.js:1 | reset leaves 2 -> zero";
if (stage === "diagnose") assert.ok(prompt.includes("broken"));
if (stage === "design") {
	assert.equal(prompt.split(witness).length, 2);
	assert.ok(!prompt.includes("broken") && prompt.includes("Design boundaries"));
}
if (stage === "implement") fs.writeFileSync(candidate, prompt.includes("Independently recheck") ? "fixed" : "partial");
const note = stage === "diagnose" ? witness : "APPROVED Reset tested";
` });
	assert.equal(row.status, "done", row.reason);
	assert.equal(row.model, model);
	assert.equal(row.sessions[1].context.diagnosisReused, true);
	assert.equal(row.planningModel, planningModel);
	assert.deepEqual(row.sessions.slice(0, 2).map(s => [s.role, s.model]),
		[["implementer", planningModel], ["architect", planningModel]]);
	assert.ok(row.sessions.slice(2).every(s => s.model === model));
	assert.equal(row.recovery.failed.sessions[0].model, model);
	const { attempts } = withControls(row);
	assert.ok(attempts.at(-1).accepted);
	delete attempts[0].planningModel;
	assert.ok(report(attempts).attempts.every(r => !r.comparable));
	for (const s of [...row.sessions, ...row.recovery.failed.sessions]) {
		const original = s.model;
		s.model = original === model ? planningModel : model;
		assert.equal(validSessionModels(row), false);
		delete s.model;
		assert.equal(validSessionModels(row), false);
		s.model = original;
	}
});

test("Missing, unscoped or stale findings require normal design inputs", t => {
	const root = mkdtempSync(join(tmpdir(), "diagnosis-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const file = join(root, "counter.js");
	writeFileSync(file, "broken");
	const cache = diagnosisContext(root, { files: ["counter.js"], scope: "web" }, "Task");
	for (const note of ["ok", "other.js:1 | two -> zero", "counter.js:2 | two -> zero", "counter.js:1 | two"]) {
		cache.remember(note, "base");
		assert.equal(cache.design({}, "base"), undefined);
	}
	cache.remember("counter.js:1 | two -> zero", "base");
	assert.equal(cache.design({}, "changed"), undefined);
	assert.match(cache.design({}, "base"), /two -> zero/);
	writeFileSync(file, "fixed");
	assert.equal(cache.design({}, "base"), undefined);
});
