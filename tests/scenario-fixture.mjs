import { requiredFullChecks } from "../.agents/scripts/check-inventory.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { fileURLToPath } from "node:url";

const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
const dependencies = fileURLToPath(new URL("../node_modules", import.meta.url));

export function fixture(t, compact = false) {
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
	writeFileSync(join(project, ".agents/scripts/check-runner.mjs"), [
		'import { appendFileSync, readFileSync } from "node:fs";',
		'if (!import.meta.main) throw new Error("Custom check runner is CLI-only");',
		`if (process.argv[2] === "full") for (const name of ${JSON.stringify(requiredFullChecks("product", project, {}).filter(name => name !== "Web checks"))})`,
		'  appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({ name, durationMs: 1, status: "passed" }) + "\\n");',
		'const passedTests = JSON.parse(readFileSync("apps/web/src/scenario-fixture.test.ts"));',
		'appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({',
		'  name: "Web checks", durationMs: 1, status: "passed", passedTests,',
		'}) + "\\n");',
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
		writeFileSync(join(tree, "apps/web/src/scenario-fixture.test.ts"), JSON.stringify(names));
		writeFileSync(join(tree, "apps/web/src/scenario-fixture.ts"), "export const implemented = true;\n");
	};
	const report = () => readFileSync(join(project, ".work/reports/demo/report.md"), "utf8");
	return { run, reject, put, report, specFile, spec };
}
