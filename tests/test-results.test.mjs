import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { runChecks } from "../.agents/scripts/check-runner.mjs";
import { matchScenarios } from "../.agents/scripts/scenario-evidence.mjs";

test("[scenario-evidence] Named tests cover the change", async t => {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-test-results-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	mkdirSync(join(cwd, "tests"));
	writeFileSync(join(cwd, "tests", "fixture.test.mjs"), `
		import { test } from "node:test";
		import { strictEqual } from "node:assert";
		test("[sample] Actual pass", () => strictEqual(process.env.BROCCOLI_SCENARIO_ID, undefined));
		test.skip("[sample] Skipped", () => {});
		test.todo("[sample] Todo");
		test("[other] Unrelated", () => console.log("✔ [sample] Lookalike"));
	`);
	// Use the real Node runner while keeping unrelated project checks out of the fixture.
	writeFileSync(join(cwd, "package.json"), JSON.stringify({
		name: "fixture",
		scripts: { "artifacts:validate": "node --version", "workspace:test": "node --version", "workspace:build": "node --version" },
	}));
	writeFileSync(join(cwd, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	const steps = [];
	writeFileSync(join(cwd, "cargo"), `#!${process.execPath}
console.log("test sample::native_pass ... ok");
`, { mode: 0o755 });
	const env = { ...process.env, PATH: cwd + delimiter + process.env.PATH, BROCCOLI_SCENARIO_ID: "sample" };
	delete env.NODE_TEST_CONTEXT;

	assert.equal(await runChecks({
		cwd, env, project: "harness", mode: "check", onStep: step => steps.push(step),
	}), true);
	assert.deepEqual(steps.find(step => step.name === "Rust tests")?.passedTests, ["sample::native_pass"]);
	assert.equal(matchScenarios("sample", ["Native pass"], steps, [])[0].status, "passed");
	assert.equal(matchScenarios("other", ["Native pass"], steps, [])[0].status, "missing");
	assert.deepEqual(steps.find(step => step.name === "Harness tests")?.passedTests, ["[sample] Actual pass"]);
});
