import { requiredFullChecks } from "../.agents/scripts/check-runner.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
const dependencies = fileURLToPath(new URL("../node_modules", import.meta.url));

function fixture(t, compact = false) {
	const temp = mkdtempSync(join(tmpdir(), "broccoli-scenario-"));
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	const project = join(temp, "project");
	const bin = join(temp, "bin");
	mkdirSync(bin);
	const env = { ...process.env, PATH: bin + delimiter + process.env.PATH };
	delete env.BROCCOLI_SCENARIO_ID;
	function invoke(cwd, executable, args, expected = 0) {
		const result = spawnSync(executable, args, { cwd, encoding: "utf8", env });
		if (result.error) throw result.error;
		const output = result.stdout + result.stderr;
		assert.equal(result.status, expected, output);
		return output;
	}
	invoke(temp, process.execPath, [generator, "create", "project"]);
	mkdirSync(join(project, "node_modules"));
	for (const dependency of ["yaml", "smol-toml"])
		symlinkSync(join(dependencies, dependency), join(project, "node_modules", dependency), "dir");
	for (const executable of ["cargo", "rustc", "pnpm"]) {
		const version = executable === "pnpm" ? "11.25.0" : "1.98.0";
		writeFileSync(join(bin, executable),
			'#!/bin/sh\ncase "$1" in --version) echo ' + version + ';; install) [ "$2" = --frozen-lockfile ];; check:ci) exec node .agents/scripts/check-runner.mjs full;; *) exit 2;; esac\n',
			{ mode: 0o755 });
	}
	copyFileSync(join(project, ".agents/scripts/check-runner.mjs"), join(project, ".agents/scripts/fixture-runner.mjs"));
	writeFileSync(join(project, ".agents/scripts/check-runner.mjs"), [
		'export { requiredFullChecks } from "./fixture-runner.mjs";',
		'if (import.meta.main) {',
		'const { appendFileSync, readFileSync } = await import("node:fs");',
		`if (process.argv[2] === "full") for (const name of ${JSON.stringify(requiredFullChecks("product", project, {}).filter(name => name !== "Web checks"))})`,
		'  appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({ name, durationMs: 1, status: "passed" }) + "\\n");',
		'const passedTests = JSON.parse(readFileSync("apps/web/src/scenario-fixture.json"));',
		'appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({',
		'  name: "Web checks", durationMs: 1, status: "passed", passedTests,',
		'}) + "\\n");',
		'}',
	].join("\n"));
	const git = (...args) => invoke(project, "git", [
		"-c", "core.hooksPath=/dev/null", "-c", "user.name=Fixture",
		"-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args,
	]);
	git("init", "-b", "main");
	git("add", ".");
	git("commit", "-m", "Generated baseline");
	const run = (action, ...args) =>
		invoke(project, process.execPath, [".agents/scripts/workflow.mjs", action, "demo", ...args]);
	const reject = (action, ...args) =>
		invoke(project, process.execPath, [".agents/scripts/workflow.mjs", action, "demo", ...args], 1);
	const start = (...flags) => run("start", "feature", "Handle both cases", "--scope", "web", "--mode", "solo", ...flags);
	if (!compact) start();
	const tree = join(project, ".work", "trees", "demo");
	const delta = "openspec/changes/demo/specs/example";
	const scenarios = join(compact ? project : tree, delta);
	mkdirSync(scenarios, { recursive: true });
	const specFile = join(tree, delta, "spec.md");
	const spec = [
		"## ADDED Requirements", "", "### Requirement: Handle cases",
		"The feature SHALL handle both cases.", "",
		"#### Scenario: Case A", "- **WHEN** A is requested", "- **THEN** handle A", "",
		"#### Scenario: Case B", "- **WHEN** B is requested", "- **THEN** handle B", "",
	].join("\n");
	writeFileSync(join(scenarios, "spec.md"), spec);
	if (compact) {
		git("add", "openspec");
		git("commit", "-m", "Agreed scenarios");
		assert.match(start("--size", "small"), /active implement/);
	} else {
		for (const stage of ["discovery", "requirements", "design", "implement"])
			run("pass", "Finished " + stage);
	}
	const put = (names) => {
		writeFileSync(join(tree, "apps/web/src/scenario-fixture.json"), JSON.stringify(names));
		writeFileSync(join(tree, "apps/web/src/scenario-fixture.ts"), "export const implemented = true;\n");
	};
	const report = () => readFileSync(join(project, ".work/reports/demo/report.md"), "utf8");
	return { run, reject, put, report, specFile, spec };
}

test("[scenario-evidence] Unrelated results stay blocked", (t) => {
	const { run, reject, put, report, specFile, spec } = fixture(t);
	put(["[other] Case A", "[demo] Unrelated"]);
	writeFileSync(specFile, spec.split("#### Scenario: Case B")[0]);
	assert.match(reject("verify", "One scenario removed"), /Scenario titles changed/);
	writeFileSync(specFile, spec);
	assert.match(reject("verify", "The suite exited successfully"), /Case A/);
	assert.match(report(), /Case B/);
	assert.match(report(), /Blocked/);
	run("resume", "Retry with Case A covered");
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Case A executed", "--full"), /Case B/);
	run("resume", "Retry with both cases covered");
	put(["[demo] Case A", "[demo] Case B"]);
	assert.match(run("verify", "Both checks executed"), /active deliver/);
	assert.match(report(), /Web checks/);
	put(["[demo] Case A"]);
	assert.match(reject("pass", "Old evidence"), /Candidate changed/);
	run("back", "verify", "Candidate changed");
	assert.match(reject("verify", "Repeat checks on changed candidate"), /Case B/);
	run("resume", "Restored Case B coverage");
	put(["[demo] Case A", "[demo] Case B"]);
	run("verify", "Both checks executed");
	assert.match(run("pass", "Delivery"), /done deliver/);
});

test("[scenario-evidence] Manual observation is visible", (t) => {
	const { run, reject, put, report } = fixture(t);
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Inspected manually"), /Case B/);
	run("resume", "Record the observation explicitly");
	assert.match(run("verify", "Case A executed", "--manual", "Case B=Observed B in the local app"), /active deliver/);
	assert.match(report(), /manual/i);
	assert.match(report(), /Observed B in the local app/);
	assert.match(report(), /Web checks/);
	assert.match(run("pass", "Delivery"), /done deliver/);
});

test("[solo-overhead] Compact Solo keeps evidence and recovery", (t) => {
	const { run, reject, put, specFile, spec } = fixture(t, true);
	run("block", "Interrupted");
	const blocked = run("status");
	assert.match(blocked, /Case B/);
	assert.match(blocked, /workflow resume demo/);
	run("resume", "Continue");
	writeFileSync(specFile, spec.split("#### Scenario: Case B")[0]);
	assert.match(reject("pass", "Lost B"), /Scenario titles changed/);
	writeFileSync(specFile, spec);
	put(["[demo] Case A"]);
	run("pass", "Implemented");
	assert.match(reject("verify", "Incomplete"), /Case B/);
	run("resume", "Covered both");
	put(["[demo] Case A", "[demo] Case B"]);
	run("verify", "Both green");
	put(["[demo] Case A"]);
	assert.match(reject("pass", "Stale"), /Candidate changed/);
	put(["[demo] Case A", "[demo] Case B"]);
	assert.match(run("pass", "Deliver"), /done deliver/);
	assert.doesNotMatch(run("status"), /action: (work|finish)/);
});
