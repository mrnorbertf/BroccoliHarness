import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

const map = `# Roadmap

## Now

## Next

- \`ship\` (after demo) Publish result
- \`demo\` Show example

## Later

- \`later\` Next version

## Ideas

- \`idea\` Try it

## Done
`;
function fixture(t) {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-map-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const cwd = join(dir, "demo");
	const run = (script, ...args) => {
		const res = spawnSync(process.execPath, [resolve(script), ...args], {
			cwd: existsSync(cwd) ? cwd : dir, encoding: "utf8",
		});
		assert.equal(res.status, 0, res.stderr + res.stdout);
		return res.stdout;
	};
	run("scripts/broccoli.mjs", "create", "demo");
	// Mock checks replace package.json. Keep pnpm from rewriting the fixture lockfile.
	writeFileSync(join(cwd, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	const file = join(cwd, "ROADMAP.md");
	const read = () => readFileSync(file, "utf8");
	const write = (text) => writeFileSync(file, text);
	const cli = (...args) => run(".agents/scripts/roadmap.mjs", ...args);
	const workflow = (...args) => run(".agents/scripts/workflow.mjs", ...args);
	const fail = (name, ...args) => {
		const res = spawnSync(process.execPath, [resolve(".agents/scripts/" + name + ".mjs"), ...args], {cwd, encoding:"utf8"});
		assert.equal(res.status, 1, res.stdout + res.stderr);
		return res.stderr;
	};
	return { cwd, read, write, cli, workflow, fail };
}

test("new project has its own roadmap and recommends only eligible Next items", (t) => {
	const { read, write, cli, fail } = fixture(t);
	assert.match(read(), /first-scenario/);
	assert.doesNotMatch(read(), /pilot-workflow/);
	assert.match(cli("next"), /first-scenario/);
	write(map);
	assert.match(cli("next"), /demo/);
	assert.equal(read(), map);
	// A legacy roadmap must still block a dependent goal without rewriting the file.
	const legacy = map.replace("after demo", "\u043f\u043e\u0441\u043b\u0435 demo");
	write(legacy);
	assert.match(cli("next"), /demo/);
	assert.doesNotMatch(cli("next"), /ship/);
	assert.equal(read(), legacy);
	write(map.replace("## Next", "## Next\n\n## Later").replace("## Later\n\n- `later`", "- `later`"));
	assert.doesNotMatch(cli("next"), /ship|demo|idea|later/);
	for (const broken of [
		map.replace("`later`", "`demo`"),
		map.replace("after demo", "after missing"),
		map.replace("Show", "(after ship) Show"),
		map.replace("## Done", "## Ideas"),
		map.replace("after demo", "after "),
	]) {
		write(broken);
		assert.match(fail("roadmap", "check"), /ROADMAP/);
		fail("workflow", "check");
		assert.equal(read(), broken);
	}
});

test("workflow moves a linked outcome only after verification, and reopens it", (t) => {
	const { cwd, read, write, cli, workflow, fail } = fixture(t);
	write(map);
	assert.equal(spawnSync("git", ["init", "-q"], {cwd}).status, 0);
	const check = (code) => writeFileSync(join(cwd, "package.json"),
		JSON.stringify({ private:true, scripts: { "check:ci": "node -e \"process.exit(" + code + ")\"" } }));
	check(1);
	fail("workflow", "start", "ship", "feature", "too soon");
	assert.equal(read(), map);
	assert.ok(!existsSync(join(cwd, ".work/ship.yaml")));
	workflow("start", "demo", "bugfix", "private note");
	assert.match(read(), /## Now\s+- `demo`/);
	assert.doesNotMatch(cli("next"), /ship/);
	const active = read();
	for (let i = 0; i < 3; i++) workflow("pass", "demo", "step");
	fail("workflow", "verify", "demo", "broken");
	assert.match(cli("status"), /blocked/);
	assert.equal(read(), active);
	check(0);
	workflow("resume", "demo", "retry");
	workflow("verify", "demo", "private note");
	assert.equal(read(), active);
	write(active.replace("example", "example 2"));
	fail("workflow", "pass", "demo", "stale");
	workflow("back", "demo", "verify", "recheck");
	workflow("verify", "demo", "ok");
	workflow("pass", "demo", "private note");
	assert.match(read(), /## Done\s+- `demo` Show example 2.*check:ci/);
	assert.doesNotMatch(read(), /private note/);
	assert.match(cli("next"), /ship/);
	const accepted = read();
	write(accepted.replace("Show example 2", "Show something else"));
	assert.match(fail("roadmap", "check"), /Accepted roadmap text changed/);
	assert.doesNotMatch(cli("next"), /ship/);
	workflow("report", "demo");
	const report = () => readFileSync(join(cwd, ".work/reports/demo/report.md"), "utf8");
	assert.match(report(), /Acceptance invalid/);
	write(accepted);
	workflow("report", "demo");
	assert.match(report(), /Verification 1 · Blocked/);
	assert.match(report(), /Verification retry/);
	assert.doesNotMatch(report(), /Acceptance invalid/);
	workflow("back", "demo", "implement", "fix");
	assert.equal(read(), active.replace("example", "example 2"));
	assert.doesNotMatch(cli("next"), /ship/);
	workflow("pass", "demo", "fixed");
	workflow("verify", "demo", "ok");
	workflow("pass", "demo", "accepted");
	rmSync(join(cwd, ".work"), {recursive: true});
	assert.match(cli("next"), /ship/);
	assert.equal(read().match(/`demo`/g).length, 1);
});

test("research and unrelated work cannot publish local notes or promote ideas", (t) => {
	const { read, write, workflow, fail, cli } = fixture(t);
	write(map);
	assert.match(fail("workflow", "start", "demo", "research", "question"), /research/);
	workflow("start", "research-demo", "research", "question");
	for (let i = 0; i < 4; i++) workflow("pass", "research-demo", "finding");
	workflow("start", "small-fix", "bugfix", "private");
	assert.equal(read(), map);
	write(map.replace("## Next", "## Next\n\n- `research-demo` Taken ID"));
	assert.doesNotMatch(cli("next"), /research-demo/);
	workflow("start", "demo", "feature", "implementation");
	assert.match(read(), /## Now\s+- `demo`/);
});

test("delivery detects code changes before git init", (t) => {
	const { cwd, read, write, workflow, fail } = fixture(t);
	write(map);
	writeFileSync(join(cwd, "package.json"), JSON.stringify({
		private: true, scripts: { "check:ci": "node --version" },
	}));
	workflow("start", "demo", "bugfix", "fix");
	for (let i = 0; i < 3; i++) workflow("pass", "demo", "step");
	workflow("verify", "demo", "ok");
	writeFileSync(join(cwd, "apps/backend/src/main.rs"), "// changed");
	assert.match(fail("workflow", "pass", "demo", "stale"), /verify/);
	assert.match(read(), /## Now\s+- `demo`/);
});

test("reopened prerequisites also block indirect dependents and a locked update can be retried", (t) => {
	const { cwd, cli, read, write, workflow, fail } = fixture(t);
	write(map.replace("- `demo` Show example", "- `demo` (after prep) Show example")
		.replace("## Done", "## Done\n\n- `prep` (after later) Check preparation"));
	assert.doesNotMatch(cli("next"), /ship|demo/);
	fail("workflow", "start", "demo", "feature", "blocked");
	write(map);
	workflow("start", "another", "research", "question");
	const lock = join(cwd, ".work/roadmap.lock");
	writeFileSync(lock, "held");
	fail("workflow", "start", "demo", "feature", "retry");
	assert.equal(read(), map);
	assert.ok(!existsSync(join(cwd, ".work/demo.yaml")));
	rmSync(lock);
	workflow("start", "demo", "feature", "retry");
	assert.match(read(), /## Now\s+- `demo`/);
});

test("[acceptance-proof] Manual Done cannot mask an incomplete verification", t => {
	const { cwd, read, write, workflow, fail, cli } = fixture(t);
	write(map);
	workflow("start", "demo", "bugfix", "Keep acceptance visible");
	const file = join(cwd, ".work/demo.yaml");
	const initial = read();
	write(initial.replace("- `demo` Show example", "").replace("## Done", "## Done\n\n- `demo` Show example"));
	assert.match(fail("roadmap", "check"), /demo/);
	assert.doesNotMatch(cli("next"), /ship/);
	assert.match(cli("status"), /Now demo.*acceptance/i);
	assert.match(fail("workflow", "start", "ship", "bugfix", "Dependent"), /demo/);
	assert.equal(existsSync(join(cwd, ".work/ship.yaml")), false);
	const revision = "candidate";
	const verify = { action: "verify", stage: "verify", status: "active", revision,
		verification: { level: "full", steps: [{ name: "Suite", status: "passed" }] } };
	const done = { action: "pass", stage: "deliver", status: "done", revision };
	for (const history of [
		[done],
		[{ ...verify, status: "blocked" }, done],
		[{ ...verify, revision: "other" }, done],
		[verify, { action: "back" }, done],
		[verify, done, { ...verify, action: "integration", status: "blocked" }],
		[{ ...verify, application: { status: "passed", recovery: { failed: 3 } } }, done],
		...["failed", "skipped"].map(status => [{ ...verify, verification: {
			level: "full", steps: [{ name: "Suite", status }] } }, done]),
	]) {
		writeFileSync(file, JSON.stringify({ version: 1, change: "demo", route: "bugfix", status: "done",
			stage: "deliver", revision, history }));
		assert.match(fail("roadmap", "check"), /demo/);
		assert.doesNotMatch(cli("next"), /ship/);
	}
});
