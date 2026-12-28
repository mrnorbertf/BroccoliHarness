import { native } from "./native.mjs";
import { requiredFullChecks } from "../.agents/scripts/check-inventory.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { fileURLToPath } from "node:url";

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
	invoke(temp, native, ["generator", "create", "project"]);
	// This fixture verifies scenario matching in a library with a synthetic
	// reporter. It has no application launch or service dependencies.
	const manifest = join(project, "package.json");
	const pkg = JSON.parse(readFileSync(manifest, "utf8"));
	delete pkg.scripts.dev;
	delete pkg.scripts.api;
	writeFileSync(manifest, JSON.stringify(pkg));
	mkdirSync(join(project, "node_modules"));
	for (const dependency of ["yaml", "smol-toml"])
		symlinkSync(join(dependencies, dependency), join(project, "node_modules", dependency), "dir");
	const tools = {
		cargo: 'case "$1" in --version) echo "1.98.0";; build) exit 0;; *) exit 2;; esac',
		rustc: '[ "$1" = --version ] && echo "1.98.0"',
		pnpm: `case "$1" in
		--version) echo "11.25.0";;
		install) [ "$2" = --frozen-lockfile ];;
		check:ci) exec node .agents/scripts/check-runner.mjs full;;
		artifacts:validate|plan) exit 0;;
		roadmap|workflow) [ "$2" = check ];;
		--filter)
			[ "$2" = web ] || exit 2
			case "$3" in
				check) exec node focused-web.mjs "$@";;
				build) exit 0;;
				*) exit 2;;
			esac;;
		exec) [ "$2" = playwright ] && [ "$3" = test ];;
		*) exit 2;;
		esac`,
	};
	for (const [tool, script] of Object.entries(tools))
		writeFileSync(join(bin, tool), "#!/bin/sh\n" + script + "\n", { mode: 0o755 });
	writeFileSync(join(project, "focused-web.mjs"), `
		import { readFileSync } from "node:fs";
		import { pathToFileURL } from "node:url";
		const reporterPath = process.argv.find(arg => arg.startsWith("--reporter=/"));
		if (reporterPath) {
			const { default: Reporter } = await import(pathToFileURL(reporterPath.slice("--reporter=".length)));
			const reporter = new Reporter();
			for (const name of JSON.parse(readFileSync("apps/web/src/scenario-fixture.test.ts")))
				reporter.onTestCaseResult({ name, options: {}, result: () => ({ state: "passed" }) });
		}
	`);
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
		invoke(project, native, ["workflow", action, "demo", ...args]);
	const reject = (action, ...args) =>
		invoke(project, native, ["workflow", action, "demo", ...args], 1);
	const start = (...flags) => run("start", "feature", "Handle both cases", "--scope", "web", "--mode", "solo", ...flags);
	if (!compact) start();
	const tree = join(project, ".work", "trees", "demo");
	const change = "changes/demo";
	const scenarios = join(compact ? project : tree, change);
	mkdirSync(scenarios, { recursive: true });
	const proposalFile = join(tree, change, "proposal.md");
	const proposal = [
		"## Goal", "Handle both cases.", "", "## Why", "Users require both operations.", "",
		"## Approach", "Verify each request independently.", "",
		"### Scenario: Case A", "When A is requested, handle A.", "",
		"### Scenario: Case B", "When B is requested, handle B.", "",
	].join("\n");
	writeFileSync(join(scenarios, "proposal.md"), proposal);
	writeFileSync(join(scenarios, "design.md"), "# Case handling\n\n[Proposal](proposal.md)\n\nDispatch A and B independently.\n");
	if (compact) {
		git("add", "changes");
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
	const readGraph = () => JSON.parse(readFileSync(join(tree, "graphify-out", change, "graph.json"), "utf8"));
	return { project, run, reject, put, report, proposalFile, proposal, readGraph };
}
