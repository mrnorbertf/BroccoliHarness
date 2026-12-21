import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const runner = fileURLToPath(new URL("../.agents/scripts/check-runner.mjs", import.meta.url));

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-check-runner-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const trace = join(cwd, "trace.jsonl");
	const timings = join(cwd, "timings.jsonl");
	for (const tool of ["pnpm", "cargo"]) {
		writeFileSync(join(cwd, tool), `#!${process.execPath}
const args = process.argv.slice(2);
require("node:fs").appendFileSync(process.env.TRACE, JSON.stringify({
	tool: ${JSON.stringify(tool)}, args, timingFile: process.env.BROCCOLI_CHECK_TIMINGS_FILE,
}) + "\\n");
if (args.includes(process.env.FAIL)) process.exitCode = 1;
`, { mode: 0o755 });
	}
	const records = path => readFileSync(path, "utf8").trimEnd().split("\n").map(JSON.parse);
	return {
		cwd,
		run: (args, input = {}) => spawnSync(process.execPath, [runner, ...args], {
			cwd,
			env: {
				...process.env,
				NODE_TEST_CONTEXT: undefined,
				PATH: cwd + delimiter + process.env.PATH,
				TRACE: trace,
				BROCCOLI_CHECK_TIMINGS_FILE: timings,
				...input,
			},
			encoding: "utf8",
		}),
		commands: () => records(trace).map(({ tool, args, timingFile }) => {
			assert.equal(timingFile, undefined);
			return [tool, ...args].join(" ");
		}),
		timings: () => records(timings),
	};
}

test("product CI runs the checks once and keeps builds before Playwright", t => {
	const f = fixture(t);
	let result = f.run(["product", "check"]);
	assert.equal(result.status, 0, result.stderr);
	result = f.run(["product", "ci"]);
	assert.equal(result.status, 0, result.stderr);
	const commands = f.commands();
	assert.deepEqual([...commands].sort(), [
		"pnpm plan", "pnpm workflow check", "pnpm spec:validate", "cargo fmt --all -- --check",
		"cargo clippy --workspace --all-targets --locked -- -D warnings", "cargo test --workspace --locked",
		"pnpm --filter web check", "cargo build --locked", "pnpm dashboard:build", "pnpm --filter web build", "pnpm exec playwright test",
	].sort());
	for (const build of ["cargo build --locked", "pnpm dashboard:build", "pnpm --filter web build"]) {
		assert.ok(commands.indexOf(build) < commands.indexOf("pnpm exec playwright test"));
	}
	assert.equal(f.timings().length, commands.length);
	assert.ok(f.timings().every(step => step.status === "passed" && Number.isInteger(step.durationMs)));
});

test("harness full checks include Workspace and the generated browser path", t => {
	const f = fixture(t);
	mkdirSync(join(f.cwd, "tests"));
	writeFileSync(join(f.cwd, "tests", "fixture.test.mjs"), "console.log('Harness fixture ran');\n");
	writeFileSync(join(f.cwd, "tests", "bootstrap.mjs"), "console.log('Generated fixture ran');\n");
	let result = f.run(["harness", "check"]);
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stdout, /Harness fixture ran/);
	result = f.run(["harness", "ci"]);
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stdout, /Generated fixture ran/);
	assert.deepEqual(f.commands().sort(), ["pnpm spec:validate", "pnpm workspace:build", "pnpm workspace:test"]);
	assert.ok(f.timings().some(step => step.name === "Generated project and browser" && step.status === "passed"));
});

test("focused browser stops after a failing build and records the failure", t => {
	const f = fixture(t);
	const result = f.run(["product", "focused", "web", "browser"], { FAIL: "build" });
	assert.equal(result.status, 1, result.stderr);
	assert.ok(f.commands().includes("pnpm --filter web check"));
	assert.ok(!f.commands().includes("pnpm exec playwright test"));
	assert.ok(f.timings().some(step => step.name === "Web build" && step.status === "failed"));
});

test("focused docs reports a broken changed Markdown link without running product tests", t => {
	const f = fixture(t);
	writeFileSync(join(f.cwd, "README.md"), "[Broken](missing.md)\n");
	const result = f.run(["product", "focused", "docs"], {
		BROCCOLI_DOC_FILES: JSON.stringify(["README.md"]),
	});
	assert.equal(result.status, 1, result.stderr);
	assert.match(result.stderr, /README\.md.*missing\.md/);
	assert.deepEqual(f.commands().sort(), ["pnpm roadmap check", "pnpm spec:validate"]);
	assert.ok(f.timings().some(step => step.name === "Markdown" && step.status === "failed"));
});

test("quick checks use only supported changed files and formatting", t => {
	const f = fixture(t);
	const result = f.run(["product", "quick", "web", "rust"], {
		BROCCOLI_QUICK_FILES: JSON.stringify(["apps/web/src/view.tsx", "apps/web/index.html", "README.md"]),
	});
	assert.equal(result.status, 0, result.stderr);
	assert.deepEqual(f.commands().sort(), [
		"pnpm plan", "pnpm workflow check", "pnpm spec:validate", "pnpm roadmap check",
		"pnpm --filter web exec biome check src/view.tsx", "cargo fmt --all -- --check",
	].sort());
});

test("unknown focused groups fail closed", t => {
	const f = fixture(t);
	const result = f.run(["product", "focused", "typo"]);
	assert.equal(result.status, 1);
	assert.match(result.stderr, /check group/i);
});

test("full verification catches changed documentation before expensive suites", t => {
	const f = fixture(t);
	writeFileSync(join(f.cwd, "README.md"), "[Broken](missing.md)\n");
	const result = f.run(["product", "check"], { BROCCOLI_DOC_FILES: '["README.md"]' });
	assert.equal(result.status, 1);
	assert.match(result.stderr, /unavailable Markdown link/);
	assert.deepEqual(f.commands(), ["pnpm spec:validate"]);
});

test("removed documentation cannot leave an inbound link broken", t => {
	const f = fixture(t);
	writeFileSync(join(f.cwd, "README.md"), "[Moved](before.md)\n");
	const result = f.run(["product", "focused", "docs"], { BROCCOLI_DOC_FILES: '["before.md"]' });
	assert.equal(result.status, 1);
	assert.match(result.stderr, /README\.md.*before\.md/);
});

test("full retries prioritize a failing build and still require every gate after recovery", t => {
	const f = fixture(t);
	const priority = { BROCCOLI_FAILED_CHECKS: "API build", BROCCOLI_REUSE: "API build,Playwright" };
	assert.equal(f.run(["product", "ci"], { ...priority, FAIL: "build" }).status, 1);
	const builds = ["cargo build --locked", "pnpm --filter web build", "pnpm dashboard:build"];
	assert.deepEqual(f.commands().sort(), builds);
	assert.equal(f.run(["product", "ci"], priority).status, 0);
	assert.deepEqual(f.commands().slice(3, -1).sort(), builds);
	assert.equal(f.commands().at(-1), "pnpm exec playwright test");
});

test("[execution-cost] Prioritize failed CI lanes without serializing independent lanes", t => {
	const f = fixture(t);
	mkdirSync(join(f.cwd, "tests"));
	writeFileSync(join(f.cwd, "tests", "fixture.test.mjs"), `
		import fs from "node:fs";
		const deadline = Date.now() + 5000;
		while (!fs.readFileSync(process.env.TRACE, "utf8").includes("workspace:test")) {
			if (Date.now() > deadline) throw new Error("Workspace blocked by Harness");
			Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
		}
	`);
	const result = f.run(["harness", "check"], { BROCCOLI_FAILED_CHECKS: "Harness tests" });
	assert.equal(result.status, 0, result.stdout + result.stderr);
	assert.deepEqual(f.timings().map(step => step.name).sort(),
		["Harness tests", "OpenSpec", "Workspace build", "Workspace tests"]);
});

test("[execution-cost] Run every required final CI check", t => {
	const f = fixture(t);
	const result = f.run(["product", "check"], {
		BROCCOLI_FAILED_CHECKS: "Web checks", BROCCOLI_REUSE: "Rust tests", FAIL: "test",
	});
	assert.equal(result.status, 1);
	assert.equal(f.timings().find(step => step.name === "Rust tests").status, "failed");
	assert.equal(f.timings().find(step => step.name === "Web checks").status, "passed");
});


test("a failed formatting retry still stops before expensive checks", t => {
	const f = fixture(t);
	const result = f.run(["product", "check"], { BROCCOLI_FAILED_CHECKS: "Rust format", FAIL: "fmt" });
	assert.equal(result.status, 1);
	assert.deepEqual(f.commands(), ["pnpm spec:validate", "cargo fmt --all -- --check"]);
});
