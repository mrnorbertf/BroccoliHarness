import { lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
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
	for await (const { type, data } of events)
		if (type === "test:pass" && data.details?.type === "test" && !data.skip && !data.todo)
			yield JSON.stringify(data.name) + "\n";
}

export function testResults(step, cwd, env, id) {
	const kind = step.testRunner;
	if (!kind || !/^[a-z][a-z0-9-]{0,62}$/.test(id ?? "")) return;
	if (kind === "workspace" && JSON.parse(readFileSync(join(cwd, "package.json"), "utf8")).scripts?.["workspace:test"]
		!== "node --test workspace/tests/*.test.mjs") return;
	const dir = mkdtempSync(join(tmpdir(), "broccoli-test-results-"));
	const file = join(dir, "results");
	const childEnv = { ...env };
	let { args, file: command } = step;
	const rustNames = [];
	if (kind === "cargo") {
		args = [...args, "--", "--format", "pretty"];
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
	} else {
		command = process.execPath;
		args = ["--test", "--test-reporter=spec", "--test-reporter-destination=stdout",
			"--test-reporter=" + reporter, "--test-reporter-destination=" + file,
			kind === "workspace" ? "workspace/tests/*.test.mjs" : "tests/*.test.mjs"];
	}
	return {
		command, args, env: childEnv, pipe: kind === "cargo",
		observe(stream) {
			const module = id.replaceAll("-", "_");
			stream.pipe(process.stdout, { end: false });
			const lines = createInterface({ input: stream });
			lines.on("line", line => {
				const name = /^test ([\p{L}\p{N}_:]+) \.\.\. ok$/u.exec(line)?.[1];
				if (name?.split("::").at(-2) === module) rustNames.push(name);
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
					const stat = lstatSync(file, { throwIfNoEntry: false });
					titles = stat?.isFile() && stat.size <= 16 * 1024 ** 2
						? readFileSync(file, "utf8").split("\n").filter(Boolean).map(JSON.parse) : [];
				}
				return [...new Set([...titles].filter(title => typeof title === "string" &&
					title.startsWith("[" + id + "] ")))].sort();
			} catch (error) {
				console.error("Could not read " + kind + " test results: " + error.message);
				return [];
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		},
	};
}
