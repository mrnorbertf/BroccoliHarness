import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { readScenarios, matchScenarios, manualExceptions } from "../.agents/scripts/scenario-evidence.mjs";

const passed = (...passedTests) => [{ name: "Web checks", status: "passed", passedTests }];

test("[scenario-evidence] Lightweight planning", t => {
	const cwd = mkdtempSync(join(tmpdir(), "scenarios-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const active = join(cwd, "openspec/changes/demo");
	const archived = join(cwd, "openspec/changes/archive/2026-12-20-demo");
	assert.deepEqual(readScenarios(cwd, "demo"), []);
	mkdirSync(join(active, "specs/items"), { recursive: true });
	writeFileSync(join(active, "specs/items/spec.md"), [
		"#### Scenario: Reject blanks", "~~~md", "#### Scenario: Example only", "~~~",
		"#### Scenario: Retry once",
	].join("\n"));
	assert.deepEqual(readScenarios(cwd, "demo"), ["Reject blanks", "Retry once"]);
	mkdirSync(join(cwd, "openspec/changes/archive"));
	renameSync(active, archived);
	assert.deepEqual(readScenarios(cwd, "demo"), ["Reject blanks", "Retry once"]);
	mkdirSync(active);
	assert.throws(() => readScenarios(cwd, "demo"), /ambiguous/i);
});

test("exact names cover distinct cases and unrelated or failed tests stay missing", () => {
	const names = ["Reject blanks", "Retry once"];
	const steps = [
		...passed("[demo] Reject blanks", "[demo] Retry once later", "[other] Retry once"),
		{ name: "Rust tests", status: "failed", passedTests: ["demo::retry_once"] },
	];
	const results = matchScenarios("demo", names, steps, []);
	assert.deepEqual(results.map(row => row.status), ["passed", "missing"]);
	steps.push({ name: "Rust tests", status: "reused", passedTests: ["tests::demo::retry_once"] });
	assert.deepEqual(matchScenarios("demo", names, steps, []).map(row => row.status), ["passed", "reused"]);
	assert.equal(matchScenarios("demo", [], passed("[demo-extra] Free text"), [])[0].status, "missing");
	assert.equal(matchScenarios("demo", [], passed("[demo] Free text"), [])[0].status, "passed");
});

test("manual observations are explicit, scoped and never marked passed", () => {
	const names = ["One", "Two"];
	const manual = manualExceptions(["Two=Checked on device"], names);
	assert.deepEqual(matchScenarios("demo", names, [], manual).map(row => row.status), ["missing", "manual"]);
	const both = matchScenarios("demo", names, passed("[demo] Two"), manual)[1];
	assert.equal(both.status, "passed");
	assert.equal(both.observation, "Checked on device");
	assert.equal(manualExceptions(["Filter=active=Selected"], ["Filter", "Filter=active"])[0].name, "Filter=active");
	for (const invalid of [["Unknown=observed"], ["One= "], ["One=a", "One=b"], ["ok"]])
		assert.throws(() => manualExceptions(invalid, names));
});
