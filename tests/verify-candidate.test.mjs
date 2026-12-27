import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, symlinkSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { withCargoCache } from "../.agents/scripts/cargo-cache.mjs";
import { verifyCandidate } from "../.agents/scripts/verify-candidate.mjs";

function fixture(t) {
	const cwd = realpathSync(mkdtempSync(join(tmpdir(), "broccoli-candidate-test-")));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const git = (args, dir = cwd) => {
		const result = spawnSync("git", args, { cwd: dir, encoding: "utf8" });
		assert.equal(result.status, 0, result.stderr);
		return result.stdout;
	};
	const put = (path, value) => writeFileSync(join(cwd, path), value);
	git(["init", "-q"]);
	put(".gitignore", "private.txt\n");
	put("data.txt", "original");
	put("remove.txt", "original");
	put("package.json", JSON.stringify({ scripts: { "check:ci": "node ci.cjs" } }));
	put("ci.cjs", "");
	put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
	git(["add", "."]);
	git(["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-qm", "fixture"]);
	const revision = (dir = cwd) => JSON.stringify([
		git(["rev-parse", "HEAD"], dir),
		git(["diff", "--binary", "HEAD"], dir),
		git(["diff", "--cached", "--binary"], dir),
		git(["ls-files", "--others", "--exclude-standard", "-z"], dir).split("\0").filter(Boolean)
			.map(path => [path, readFileSync(join(dir, path), "utf8")]),
	]);
	const run = (options = {}) => {
		const prev = process.cwd();
		try {
			process.chdir(cwd);
			return verifyCandidate({ env: process.env, revision, sha: revision(), ...options });
		} finally {
			process.chdir(prev);
		}
	};
	return { cwd, git, put, run, revision };
}

test("isolated CI sees the candidate and leaves the source index and files alone", (t) => {
	const { cwd, git, put, run, revision } = fixture(t);
	put("data.txt", "staged");
	git(["add", "data.txt"]);
	put("data.txt", "unstaged");
	put("private.txt", "ignored");
	put("new.txt", "untracked");
	rmSync(join(cwd, "remove.txt"));
	put("ci.cjs", `
		const assert = require("node:assert/strict");
		const fs = require("node:fs");
		assert.notEqual(process.cwd(), ${JSON.stringify(cwd)});
		assert.equal(fs.readFileSync("data.txt", "utf8"), "unstaged");
		assert.equal(fs.readFileSync("new.txt", "utf8"), "untracked");
		assert.equal(fs.existsSync("remove.txt"), false);
		assert.equal(fs.existsSync("private.txt"), false);
		assert.equal(require("node:child_process").execFileSync("git", ["show", ":data.txt"], { encoding: "utf8" }), "staged");
	`);
	const before = revision();
	const worktrees = git(["worktree", "list", "--porcelain"]);
	assert.deepEqual(run(), { isolated: true, status: 0, kind: "passed" });
	assert.equal(revision(), before);
	assert.equal(git(["worktree", "list", "--porcelain"]), worktrees);
});

test("failed and changed CI both remove the temporary worktree", (t) => {
	const { cwd, git, put, run } = fixture(t);
	const worktrees = git(["worktree", "list", "--porcelain"]);
	put("ci.cjs", "process.exit(7)");
	assert.deepEqual(run(), { isolated: true, status: 7, kind: "failed" });
	assert.equal(git(["worktree", "list", "--porcelain"]), worktrees);
	put("ci.cjs", 'require("node:fs").writeFileSync("drift.txt", "changed")');
	assert.deepEqual(run(), { isolated: true, status: 0, kind: "changed" });
	assert.equal(existsSync(join(cwd, "drift.txt")), false);
	assert.equal(git(["worktree", "list", "--porcelain"]), worktrees);
});

test("isolated checks retain their captured inputs when the source changes", (t) => {
	const { cwd, put, run, revision, git } = fixture(t);
	const worktrees = git(["worktree", "list", "--porcelain"]);
	put("ci.cjs", `
		const assert = require("node:assert/strict");
		const fs = require("node:fs");
		fs.writeFileSync(${JSON.stringify(join(cwd, "data.txt"))}, "new source");
		assert.equal(fs.readFileSync("data.txt", "utf8"), "original");
	`);
	const before = revision();
	assert.deepEqual(run(), { isolated: true, status: 0, kind: "passed" });
	assert.notEqual(revision(), before);
	assert.equal(git(["worktree", "list", "--porcelain"]), worktrees);
});

function product(t) {
	const f = fixture(t);
	f.put(".gitignore", "target/\n");
	f.put("Cargo.lock", "# lock");
	f.put("Cargo.toml", "[workspace]");
	const options = {
		source: f.cwd, candidate: f.cwd, env: { BROCCOLI_CARGO_CACHE: "1", PATH: process.env.PATH },
		state: { change: "cache" }, versions: { Cargo: "1", rustc: "1" },
	};
	return { ...f, options };
}

test("[execution-cost] Reuse opt-in task-scoped Cargo artifacts", t => {
	const { put, run, options } = product(t);
	put("ci.cjs", `
		const fs = require("node:fs");
		const file = require("node:path").join(process.env.CARGO_TARGET_DIR, "artifact");
		require("node:assert/strict").equal(fs.existsSync(file), process.env.EXPECT === "warm");
		fs.writeFileSync(file, "compiled");
		if (process.env.EXPECT !== "warm") process.exitCode = 7;
	`);
	const check = EXPECT => run({ ...options, env: { ...options.env, HOME: process.env.HOME, EXPECT },
		plan: { project: "product", level: "full" } });
	assert.equal(check("cold").status, 7);
	assert.equal(check("warm").kind, "passed");
});

test("[execution-cost] Isolate verification and fall back safely when Cargo reuse is unavailable", t => {
	const { cwd, put, options } = product(t);
	const run = (overrides = {}) => withCargoCache({ ...options, ...overrides }, env => {
		const dir = env.CARGO_TARGET_DIR;
		if (dir && dir !== "explicit") writeFileSync(join(dir, "artifact"), "compiled");
		return { kind: "passed", dir };
	}).dir;
	assert.equal(run({ env: {} }), undefined);
	assert.equal(run({ env: { ...options.env, CI: "1" } }), undefined);
	assert.equal(run({ env: { ...options.env, CARGO_TARGET_DIR: "explicit" } }), "explicit");
	assert.equal(run({ state: { change: "release-test" } }), undefined);
	const first = run();
	assert.ok(first);
	assert.equal(run(), first);
	assert.notEqual(run({ state: { change: "other" } }), first);
	assert.notEqual(run({ versions: { Cargo: "1", rustc: "2" } }), first);
	withCargoCache(options, () => {
		assert.equal(run(), undefined);
		return { kind: "passed" };
	});
	writeFileSync(join(first, "artifact"), "corrupt");
	const recovered = run();
	assert.notEqual(recovered, first);
	assert.equal(run(), recovered);
	put("Cargo.lock", "# changed");
	assert.notEqual(run(), recovered);
	const cache = join(cwd, "target", "broccoli-verify");
	rmSync(cache, { recursive: true });
	symlinkSync(tmpdir(), cache);
	assert.equal(run(), undefined);
});

test("Cargo replaces a sealed target with a read-only nested build directory", t => {
	const { options } = product(t);
	const build = () => withCargoCache(options, env => {
		const deps = join(env.CARGO_TARGET_DIR, "debug", "deps");
		mkdirSync(deps, { recursive: true });
		return { kind: "passed", deps };
	}).deps;
	const first = build();
	assert.equal(build(), first);
	chmodSync(first, 0o500);
	try {
		const replacement = build();
		assert.notEqual(replacement, first);
		assert.equal(build(), replacement);
	} finally {
		chmodSync(first, 0o700);
	}
});

test("standard full CI needs fresh passing results even after replacing the candidate scripts", t => {
	const { put, git, run } = fixture(t);
	const runner = "node .agents/scripts/check-runner.mjs harness";
	put("package.json", JSON.stringify({ name: "broccoli-harness", scripts: {
		"check:project": runner + " check",
		"check:ci:project": "pnpm check:project && " + runner + " ci",
		"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
	} }));
	git(["add", "package.json"]);
	git(["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-qm", "standard baseline"]);
	const state = { verificationBase: git(["rev-parse", "HEAD"]).trim() };
	const names = ["Artifacts", "Harness tests", "Workspace tests", "Workspace build", "Generated project and browser"];
	const bin = mkdtempSync(join(tmpdir(), "broccoli-test-results-"));
	t.after(() => rmSync(bin, { recursive: true, force: true }));
	writeFileSync(join(bin, "pnpm"), `#!${process.execPath}
const rows = JSON.parse(process.env.ROWS);
if (rows.length) rows[0].passedTests = ["x".repeat(70000)];
for (const row of rows) require("node:fs").appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE,
	JSON.stringify({durationMs: 1, status: "passed", ...row}) + "\\n");
`, { mode: 0o755 });
	const check = (rows, baseline = state) => run({
		state: baseline, plan: { project: "harness", level: "full" },
		env: { ...process.env, PATH: bin + ":" + process.env.PATH, ROWS: JSON.stringify(rows) },
	});
	const complete = names.map(name => ({ name }));
	assert.equal(check([], {}).kind, "failed");
	assert.equal(check(complete).kind, "passed");
	put("README.md", "Documentation");
	assert.equal(check(complete).kind, "failed");
	complete.push({ name: "Markdown" });
	assert.equal(check(complete).kind, "passed");
	put("package.json", JSON.stringify({ scripts: { "check:ci": "node -v" } }));
	assert.equal(check([]).kind, "failed");
	assert.equal(check(complete.slice(1)).kind, "failed");
	for (const status of ["failed", "reused"])
		assert.equal(check([...complete, { name: "Harness tests", status }]).kind, "failed");
	assert.equal(check([{ name: "Custom", status: "failed" }], {}).kind, "failed");
	assert.equal(check([], {}).kind, "passed");
});

test("focused retries rerun checks when the candidate inventory differs", t => {
	const { cwd, put, run } = fixture(t);
	const scripts = ".agents/scripts/";
	mkdirSync(join(cwd, scripts), { recursive: true });
	for (const file of ["adopted.mjs", "check-runner.mjs", "test-results.mjs", "verify-candidate.mjs", "check-inventory.mjs",
		"verification-plan.mjs", "cargo-cache.mjs"]) {
		put(scripts + file, readFileSync(new URL("../" + scripts + file, import.meta.url)));
	}
	const bin = mkdtempSync(join(tmpdir(), "broccoli-inventory-"));
	t.after(() => rmSync(bin, { recursive: true, force: true }));
	writeFileSync(join(bin, "pnpm"), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
	function retry() {
		const steps = [];
		const result = run({
			env: { ...process.env, PATH: bin + ":" + process.env.PATH }, steps,
			plan: { level: "focused", project: "harness", groups: ["docs"] },
			reuse: [{ name: "Artifacts", durationMs: 1, status: "reused" }],
		});
		assert.equal(result.kind, "passed", result.detail);
		return steps.find(step => step.name === "Artifacts").status;
	}
	assert.equal(retry(), "reused");
	const inventory = scripts + "check-inventory.mjs";
	put(inventory, readFileSync(join(cwd, inventory), "utf8").replace('"artifacts:validate"', '"custom:validate"'));
	assert.equal(retry(), "passed");
});
