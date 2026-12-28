import { lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const reporter = fileURLToPath(import.meta.url);

function json(file) {
	const stat = lstatSync(file, { throwIfNoEntry: false });
	return stat?.isFile() && stat.size <= 16 * 1024 ** 2 ? JSON.parse(readFileSync(file, "utf8")) : null;
}

function* browserTitles(suites) {
	for (const suite of suites ?? []) {
		for (const spec of suite.specs ?? [])
			if (spec.tests?.length && spec.tests.every(test => test.status === "expected" &&
				test.expectedStatus === "passed" && test.results?.some(result => result.status === "passed")))
				yield spec.title;
		yield* browserTitles(suite.suites);
	}
}

export default async function* nodeReporter(events) {
	for await (const { type, data } of events) {
		if (type === "test:pass" && data.details?.type === "test" && !data.skip && !data.todo &&
			data.name !== data.file && !(data.line === 1 && data.column === 1 &&
				data.file?.endsWith("/" + data.name)))
			yield JSON.stringify(data.name) + "\n";
	}
}

export function testResults(step, cwd, env, id) {
	const kind = step.testRunner;
	let ids = (id ?? "").split(",", 33);
	const native = kind === "adopted-js" || kind === "pytest" || step.requireCargoTests;
	if (ids.length > 32 || !ids.every(key => /^[a-z][a-z0-9-]{0,62}$/.test(key))) ids = [];
	// Invalid scenario metadata disables attribution only. Native runners
	// still have to report at least one passing test.
	if (!kind || (!native && !ids.length)) return;
	if (kind === "workspace" && JSON.parse(readFileSync(join(cwd, "package.json"), "utf8")).scripts?.["workspace:test"]
		!== "node --test workspace/tests/*.test.mjs") return;
	const dir = mkdtempSync(join(tmpdir(), "broccoli-test-results-"));
	const file = join(dir, "results");
	const childEnv = { ...env };
	let { args, file: command } = step;
	const rustNames = [];
	let cargoPasses = 0;
	if (kind === "cargo") {
		args = [...args, ...(args.includes("--") ? [] : ["--"]), "--format", "pretty"];
		delete childEnv.RUST_TEST_NOCAPTURE;
	} else if (kind === "vitest") {
		// Vitest's JSON reporter includes expected failures among passes.
		const custom = join(dir, "vitest-reporter.mjs");
		writeFileSync(custom, `
			import { appendFileSync } from "node:fs";
			export default class ScenarioReporter {
				onTestCaseResult(test) {
					if (test.result().state === "passed" && !test.options.fails)
						appendFileSync(${JSON.stringify(file)}, JSON.stringify(test.name) + "\\n");
				}
			}
		`);
		args = [...args, "--reporter=default", "--reporter=" + custom];
	} else if (kind === "playwright") {
		args = [...args, "--reporter=list,json"];
		childEnv.PLAYWRIGHT_JSON_OUTPUT_FILE = file;
		delete childEnv.PLAYWRIGHT_JSON_ONLY_FAILURES;
	} else if (kind === "adopted-js") {
		// A native Node suite receives reporters without rewriting its npm script.
		delete childEnv.NODE_TEST_CONTEXT;
		childEnv.NODE_OPTIONS = [childEnv.NODE_OPTIONS,
			"--test-reporter=spec", "--test-reporter-destination=stdout",
			"--test-reporter=" + JSON.stringify(reporter),
			"--test-reporter-destination=" + JSON.stringify(file)].filter(Boolean).join(" ");
	} else if (kind === "pytest") {
		writeFileSync(join(dir, "broccoli_pytest_results.py"), `
import json
import os
import pytest

def pytest_configure(config):
    config.addinivalue_line("markers", "broccoli(task, title): Broccoli acceptance scenario")

@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item, call):
    outcome = yield
    report = outcome.get_result()
    marker = item.get_closest_marker("broccoli")
    if report.when == "call" and report.passed and not hasattr(report, "wasxfail"):
        with open(os.environ["BROCCOLI_PYTEST_REPORT"], "a", encoding="utf-8") as output:
            output.write(json.dumps({"passed": 1}) + "\\n")
            if marker and len(marker.args) == 2 and all(isinstance(value, str) for value in marker.args):
                task, title = marker.args
                output.write(json.dumps("[" + task + "] " + title) + "\\n")
`);
		args = [...args, "-p", "no:cacheprovider", "-p", "broccoli_pytest_results"];
		childEnv.PYTHONPATH = [dir, childEnv.PYTHONPATH].filter(Boolean).join(delimiter);
		childEnv.BROCCOLI_PYTEST_REPORT = file;
	} else {
		command = process.execPath;
		args = ["--test", "--test-reporter=spec", "--test-reporter-destination=stdout",
			"--test-reporter=" + reporter, "--test-reporter-destination=" + file,
			kind === "workspace" ? "workspace/tests/*.test.mjs" : "tests/*.test.mjs"];
	}
	const rows = () => {
		const stat = lstatSync(file, { throwIfNoEntry: false });
		return stat?.isFile() && stat.size <= 16 * 1024 ** 2
			? readFileSync(file, "utf8").split("\n").filter(Boolean).map(JSON.parse) : [];
	};
	return {
		command, args, env: childEnv, pipe: kind === "cargo",
		hasPassingTests: native ? () => {
			try {
				if (kind === "cargo") return cargoPasses > 0;
				if (kind === "adopted-js") return rows().some(row => typeof row === "string");
				return rows().some(row => row?.passed > 0);
			}
			catch { return false; }
		} : undefined,
		observe(stream) {
			const modules = new Set(ids.map(key => key.replaceAll("-", "_")));
			stream.pipe(process.stdout, { end: false });
			const lines = createInterface({ input: stream });
			lines.on("line", line => {
				const name = /^test ([\p{L}\p{N}_:]+) \.\.\. ok$/u.exec(line)?.[1];
				if (name) cargoPasses++;
				if (modules.has(name?.split("::").at(-2))) rustNames.push(name);
			});
		},
		finish(passed) {
			try {
				if (!passed) return [];
				if (kind === "cargo") return [...new Set(rustNames)].sort();
				let titles;
				if (kind === "playwright") {
					titles = browserTitles(json(file)?.suites);
				} else {
					titles = rows();
				}
				return [...new Set([...titles].filter(title => typeof title === "string" &&
					ids.some(key => title.startsWith("[" + key + "] "))))].sort();
			} catch (error) {
				console.error("Could not read " + kind + " test results: " + error.message);
				return [];
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		},
	};
}
