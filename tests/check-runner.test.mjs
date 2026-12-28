import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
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
	const launches = join(cwd, "launches.jsonl");
	for (const tool of ["pnpm", "cargo"]) {
		writeFileSync(join(cwd, tool), `#!${process.execPath}
const args = process.argv.slice(2);
require("node:fs").appendFileSync(process.env.TRACE, JSON.stringify({
	tool: ${JSON.stringify(tool)}, args, timingFile: process.env.BROCCOLI_CHECK_TIMINGS_FILE,
}) + "\\n");
if (args.includes(".agents/cli/Cargo.toml") && !process.env.EMPTY_NATIVE)
	console.log("test rust_test_runtime::fixture ... ok");
if (args.includes("workspace:test") && process.env.HARNESS_READY) {
	const deadline = Date.now() + 5000;
	while (!require("node:fs").existsSync(process.env.HARNESS_READY)) {
		if (Date.now() > deadline) throw new Error("Harness blocked by Workspace");
		Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
	}
}
if (args.includes("playwright") && process.env.SERVER_LOG) {
	const stream = process.env.SERVER_STDOUT ? process.stdout : process.stderr;
	const text = process.env.SERVER_LOG;
	stream.write(text.slice(0, 7));
	setTimeout(() => stream.write(text.slice(7)), 15);
}
if (args.includes(process.env.FAIL)) process.exitCode = 1;
`, { mode: 0o755 });
	}
	const records = path => readFileSync(path, "utf8").trimEnd().split("\n").map(JSON.parse);
	return {
		cwd,
		run: (args, input = {}, nodeArgs = []) => spawnSync(
			nodeArgs.length ? process.execPath : native,
			nodeArgs.length ? [...nodeArgs, runner, ...args] : ["check-runner", ...args], {
			cwd,
			env: {
				...process.env,
				NODE_TEST_CONTEXT: undefined,
				PATH: cwd + delimiter + process.env.PATH,
				TRACE: trace,
				LAUNCHES: launches,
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
		launches: () => records(launches),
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
		"pnpm plan", "pnpm workflow check", "pnpm artifacts:validate", "cargo fmt --all -- --check",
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
	assert.deepEqual(f.commands().sort(), ["cargo test --locked --manifest-path .agents/cli/Cargo.toml --target-dir target/broccoli-cli -- --format pretty", "pnpm artifacts:validate", "pnpm workspace:build", "pnpm workspace:test"]);
	assert.ok(f.timings().some(step => step.name === "Generated project and browser" && step.status === "passed"));
});

test("[rust-test-runtime] CLI and native failures surface in CI", t => {
	const f = fixture(t);
	mkdirSync(join(f.cwd, "tests"));
	writeFileSync(join(f.cwd, "tests", "fixture.test.mjs"), "console.log('ok');\n");
	for (const env of [{ EMPTY_NATIVE: "1" }, { FAIL: ".agents/cli/Cargo.toml" }]) {
		const result = f.run(["harness", "check"], env);
		assert.equal(result.status, 1, result.stderr);
		assert.equal(f.timings().filter(step => step.name === "Rust tests").at(-1)?.status, "failed");
	}
});

test("invalid scenario IDs cannot disable the rollback runner's native test requirement", t => {
	const f = fixture(t);
	mkdirSync(join(f.cwd, "tests"));
	writeFileSync(join(f.cwd, "tests", "fixture.test.mjs"), "console.log('ok');\n");
	for (const id of ["bad id", Array(33).fill("fixture-task").join(",")]) {
		const result = f.run(["harness", "check"], {
			EMPTY_NATIVE: "1", BROCCOLI_SCENARIO_ID: id,
		}, ["--no-warnings"]);
		assert.equal(result.status, 1, result.stdout + result.stderr);
		assert.match(result.stderr, /Native test command did not report a passing test/);
	}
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
	assert.deepEqual(f.commands().sort(), ["pnpm artifacts:validate", "pnpm roadmap check"]);
	assert.ok(f.timings().some(step => step.name === "Markdown" && step.status === "failed"));
});

test("quick checks use only supported changed files and formatting", t => {
	const f = fixture(t);
	const result = f.run(["product", "quick", "web", "rust"], {
		BROCCOLI_QUICK_FILES: JSON.stringify(["apps/web/src/view.tsx", "apps/web/index.html", "README.md"]),
	});
	assert.equal(result.status, 0, result.stderr);
	assert.deepEqual(f.commands().sort(), [
		"pnpm plan", "pnpm workflow check", "pnpm artifacts:validate", "pnpm roadmap check",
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
	assert.deepEqual(f.commands(), ["pnpm artifacts:validate"]);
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
		import { writeFileSync } from "node:fs";
		writeFileSync(process.env.HARNESS_READY, "");
	`);
	const preload = join(f.cwd, "launch-trace.cjs");
	writeFileSync(preload, String.raw`
		const childProcess = require("node:child_process");
		const { appendFileSync } = require("node:fs");
		const { syncBuiltinESMExports } = require("node:module");
		const spawn = childProcess.spawn;
		childProcess.spawn = (command, args, options) => {
			appendFileSync(process.env.LAUNCHES, JSON.stringify(args[0]) + "\n");
			return spawn(command, args, options);
		};
		syncBuiltinESMExports();
	`);
	const result = f.run(["harness", "check"], {
		BROCCOLI_FAILED_CHECKS: "Workspace tests",
		HARNESS_READY: join(f.cwd, "harness-ready"),
	}, ["--require", preload]);
	assert.equal(result.status, 0, result.stdout + result.stderr);
	assert.deepEqual(f.launches().slice(0, 2), ["artifacts:validate", "workspace:test"]);
	assert.deepEqual(f.timings().map(step => step.name).sort(),
		["Artifacts", "Harness tests", "Rust tests", "Workspace build", "Workspace tests"]);
});

test("[execution-cost] Run every required final CI check", t => {
	const f = fixture(t);
	writeFileSync(join(f.cwd, "README.md"), "# Product\n");
	const retry = { BROCCOLI_FAILED_CHECKS: "Web checks", BROCCOLI_REUSE: "Rust tests,Playwright" };
	const checkNames = [
		"Markdown", "Artifacts", "Product profile", "Rust Clippy", "Rust format", "Rust tests",
		"Web checks", "Workflow rules",
	];
	const ciNames = ["API build", "Dashboard build", "Playwright", "Web build"];
	const statuses = steps => Object.fromEntries(steps.map(({ name, status }) => [name, status]));
	const passed = names => Object.fromEntries(names.map(name => [name, "passed"]));

	let result = f.run(["product", "check"], retry);
	assert.equal(result.status, 0, result.stdout + result.stderr);
	assert.equal(f.timings().length, checkNames.length);
	assert.deepEqual(statuses(f.timings()), passed(checkNames));
	result = f.run(["product", "ci"], retry);
	assert.equal(result.status, 0, result.stdout + result.stderr);
	assert.equal(f.timings().length, checkNames.length + ciNames.length);
	assert.deepEqual(statuses(f.timings().slice(checkNames.length)), passed(ciNames));

	result = f.run(["product", "check"], { ...retry, FAIL: "test" });
	assert.equal(result.status, 1, result.stdout + result.stderr);
	assert.deepEqual(statuses(f.timings().slice(checkNames.length + ciNames.length)),
		{ ...passed(checkNames), "Rust tests": "failed" });
});


test("a failed formatting retry still stops before expensive checks", t => {
	const f = fixture(t);
	const result = f.run(["product", "check"], { BROCCOLI_FAILED_CHECKS: "Rust format", FAIL: "fmt" });
	assert.equal(result.status, 1);
	assert.deepEqual(f.commands(), ["pnpm artifacts:validate", "cargo fmt --all -- --check"]);
});

test("a legacy lead receives compatible timing labels for the new artifact command", t => {
	const f = fixture(t);
	const git = (...args) => execFileSync("git", args, { cwd: f.cwd, stdio: "pipe" });
	git("init", "-q");
	const pkg = join(f.cwd, "package.json");
	writeFileSync(pkg, JSON.stringify({ version: "0.7.0", scripts: { "spec:validate": "exit 1" } }));
	git("add", "package.json");
	git("-c","user.name=Test","-c","user.email=test@example.com","-c","commit.gpgsign=false","commit","-qm","legacy");
	writeFileSync(pkg, JSON.stringify({ scripts: { "artifacts:validate": "node .agents/scripts/artifacts.mjs validate" } }));
	for (const version of ["", "2"]) {
		const result = f.run(["product", "focused", "docs"], { BROCCOLI_EVIDENCE_VERSION: version });
		assert.equal(result.status, 0, result.stderr);
	}
	assert.deepEqual(f.commands().filter(name => name.includes("validate")), ["pnpm artifacts:validate", "pnpm artifacts:validate"]);
	assert.deepEqual(f.timings().filter(step=>["OpenSpec","Artifacts"].includes(step.name)).map(step=>step.name), ["OpenSpec","Artifacts"]);
});

test("Playwright blocks split server failures even when the browser suite exits zero", t => {
	const f = fixture(t);
	for (const [line, reason, stdout] of [
		['[WebServer] recovery {"failed":3,"token":"private"}', /recovery.*3/, "1"],
		["[WebServer] thread 'main' panicked at src/main.rs:22", /panic/, ""],
		["[WebServer] UnhandledPromiseRejection: private", /unhandled/, ""],
	]) {
		const result = f.run(["product", "focused", "browser"], { SERVER_LOG: line, SERVER_STDOUT: stdout });
		assert.equal(result.status, 1, result.stderr);
		const last = f.timings().at(-1);
		assert.equal(last.status, "failed");
		assert.match(last.diagnostic, reason);
		assert.doesNotMatch(last.diagnostic, /private|token/);
	}
	const ok = f.run(["product", "focused", "browser"], {
		SERVER_LOG: '[WebServer] recovery failed: 0\nTest title: panic and unhandled errors',
	});
	assert.equal(ok.status, 0, ok.stderr);
});
