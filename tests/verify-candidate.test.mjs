import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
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
	const run = () => {
		const prev = process.cwd();
		try {
			process.chdir(cwd);
			return verifyCandidate({ env: process.env, revision, sha: revision() });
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
