import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { scenarioTitles, readScenarios, matchScenarios, manualExceptions } from "../.agents/scripts/scenario-evidence.mjs";

const passed = (...passedTests) => [{ name: "Web checks", status: "passed", passedTests }];

test("[scenario-evidence] Lightweight planning", t => {
	const cwd = mkdtempSync(join(tmpdir(), "scenarios-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const active = join(cwd, "changes/demo");
	assert.deepEqual(readScenarios(cwd, "demo"), []);
	mkdirSync(active, { recursive: true });
	writeFileSync(join(active, "proposal.md"), [
		"### Scenario: Reject blanks", "~~~md", "#### Scenario: Example only", "~~~",
		"#### Scenario: Retry once",
	].join("\n"));
	writeFileSync(join(active, "design.md"), "### Scenario: Ignore this design example");
	assert.deepEqual(readScenarios(cwd, "demo"), ["Reject blanks", "Retry once"]);
	assert.deepEqual(readScenarios(cwd, "other"), []);
});

test("proposal scenario headings are unique and skip examples", () => {
	assert.deepEqual(scenarioTitles([
		"<!--", "### Scenario: Hidden", "~~~", "-->", "    ### Scenario: Sample", "````md", "```", "### Scenario: Nested", "````",
		"### Scenario: Retry once ###", "#### Scenario: Reject blanks",
	].join("\r\n"), "demo"), ["Reject blanks", "Retry once"]);
	assert.throws(() => scenarioTitles("### Scenario: Retry\n#### Scenario: Retry", "demo"), /distinct/);
	assert.throws(() => scenarioTitles("### Scenario:  ", "demo"), /title/);
});

test("proposal reads refuse linked directories, files and traversal", t => {
	const cwd = mkdtempSync(join(tmpdir(), "scenarios-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const active = join(cwd, "changes/demo");
	mkdirSync(active, { recursive: true });
	writeFileSync(join(cwd, "example.md"), "### Scenario: External");
	symlinkSync(join(cwd, "example.md"), join(active, "proposal.md"));
	symlinkSync(active, join(cwd, "changes/other"), "dir");
	assert.throws(() => readScenarios(cwd, "demo"), /local/);
	assert.throws(() => readScenarios(cwd, "other"), /local/);
	assert.throws(() => readScenarios(cwd, "../demo"), /ID/);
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
