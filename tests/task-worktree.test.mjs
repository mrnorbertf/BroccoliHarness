import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
const workflow = fileURLToPath(new URL("../.agents/scripts/workflow.mjs", import.meta.url));

function invoke(cwd, command, args) {
	const result = spawnSync(command, args, { cwd, encoding: "utf8" });
	if (result.error) throw result.error;
	return result;
}

function checked(cwd, command, args) {
	const result = invoke(cwd, command, args);
	assert.equal(result.status, 0, result.stderr + result.stdout);
	return result.stdout.trim();
}

function fixture(t) {
	const temp = mkdtempSync(join(tmpdir(), "broccoli-task-worktree-"));
	const root = join(temp, "project");
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	checked(temp, process.execPath, [generator, "create", "project"]);
	writeFileSync(join(root, "package.json"), JSON.stringify({
		private: true,
		scripts: { "check:ci": "node ci.mjs" },
	}));
	writeFileSync(join(root, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	rmSync(join(root, "pnpm-lock.yaml"));
	writeFileSync(join(root, "ci.mjs"), `
import { strictEqual } from "node:assert";
import { existsSync, readFileSync } from "node:fs";
strictEqual(readFileSync("task.txt", "utf8"), "verified");
strictEqual(existsSync("other.txt"), false);
`);
	const git = (cwd, ...args) => checked(cwd, "git", [
		"-c", "core.hooksPath=/dev/null",
		"-c", "user.name=Broccoli Test",
		"-c", "user.email=broccoli@example.invalid",
		"-c", "commit.gpgsign=false",
		...args,
	]);
	git(root, "init", "-b", "main");
	git(root, "add", ".");
	git(root, "commit", "-m", "Fixture");
	return {
		root,
		tree: (id) => join(root, ".work", "trees", id),
		run: (...args) => checked(root, process.execPath, [workflow, ...args]),
		tryRun: (...args) => invoke(root, process.execPath, [workflow, ...args]),
		git,
	};
}

function complete(f, id, checkStale = false) {
	const target = f.tree(id);
	writeFileSync(join(target, "task.txt"), "verified");
	f.git(target, "add", "task.txt");
	f.git(target, "commit", "-m", "Implement task");
	for (const stage of ["diagnose", "design", "implement"]) f.run("pass", id, stage + " accepted");
	if (checkStale) {
		const stub = join(f.root, ".work", "pnpm");
		writeFileSync(stub, '#!/bin/sh\n[ "$1" = "--version" ] && echo "10.0.0" || touch ran\n', { mode: 0o755 });
		const failed = spawnSync(process.execPath, [workflow, "verify", id, "Check environment"], {
			cwd: f.root, encoding: "utf8", env: { ...process.env, PATH: join(f.root, ".work") + delimiter + process.env.PATH },
		});
		assert.equal(failed.status, 1);
		assert.match(failed.stdout, /Preflight failed.*11\.25\.0/);
		assert.match(readFileSync(join(f.root, ".work/feedback.jsonl"), "utf8"), /verify\.preflight/);
		assert.equal(existsSync(join(target, "ran")), false);
		rmSync(stub);
		f.run("resume", id, "Correct pnpm available");
	}
	f.run("verify", id, "Fixture check");
	if (checkStale) {
		const taskFile = join(target, "task.txt");
		writeFileSync(taskFile, "changed after verification");
		const stale = f.tryRun("pass", id, "Reject stale evidence");
		assert.equal(stale.status, 1, stale.stderr + stale.stdout);
		assert.match(stale.stderr, /Candidate changed/);
		f.git(target, "restore", "task.txt");
	}
	f.run("pass", id, "Delivered");
	return f.git(target, "rev-parse", "HEAD");
}

test("named Git tasks use their own worktree through verify, delivery and merge", (t) => {
	const f = fixture(t);
	const base = f.git(f.root, "rev-parse", "HEAD");
	f.run("start", "example", "bugfix", "Isolated task");
	const target = f.tree("example");
	assert.ok(existsSync(target), "workflow start created the task worktree");
	assert.equal(f.git(target, "branch", "--show-current"), "codex/example");
	assert.equal(f.git(target, "rev-parse", "HEAD"), base);

	const unrelated = join(f.root, "other.txt");
	writeFileSync(unrelated, "other task in progress");
	const tip = complete(f, "example", true);
	f.run("cleanup");
	assert.ok(existsSync(target), "the unmerged worktree is still available after delivery and cleanup");
	assert.equal(readFileSync(unrelated, "utf8"), "other task in progress");
	assert.equal(f.git(f.root, "rev-parse", "HEAD"), base);
	assert.equal(existsSync(join(f.root, "task.txt")), false);
	rmSync(unrelated);

	f.run("merge", "example");
	assert.equal(f.git(f.root, "rev-parse", "HEAD"), tip);
	assert.equal(readFileSync(join(f.root, "task.txt"), "utf8"), "verified");
	assert.equal(existsSync(target), false);
	assert.equal(f.git(f.root, "rev-parse", "refs/heads/codex/example"), tip);
});

test("cleanup retires a clean externally merged task and keeps private files and unfinished tasks", (t) => {
	const f = fixture(t);
	f.run("start", "example", "bugfix", "Completed example");
	const tip = complete(f, "example");
	const target = f.tree("example");
	f.git(f.root, "merge", "--ff-only", "codex/example");
	assert.equal(f.git(f.root, "rev-parse", "HEAD"), tip);
	const secret = join(target, ".env");
	writeFileSync(secret, "PRIVATE=fixture");
	f.run("start", "unfinished", "bugfix", "Work in progress");
	assert.equal(f.git(target, "status", "--porcelain"), "");
	const refused = f.tryRun("cleanup", "example");
	assert.ok(refused.status === 0 || refused.status === 1, refused.stderr + refused.stdout);
	assert.equal(readFileSync(secret, "utf8"), "PRIVATE=fixture");
	rmSync(secret);
	f.git(target, "update-index", "--assume-unchanged", "task.txt");
	writeFileSync(join(target, "task.txt"), "local edit");
	f.run("cleanup");
	assert.equal(readFileSync(join(target, "task.txt"), "utf8"), "local edit");
	f.git(target, "update-index", "--no-assume-unchanged", "task.txt");
	f.git(target, "restore", "task.txt");

	f.run("status", "example");
	assert.equal(existsSync(target), false);
	f.run("cleanup");
	assert.ok(existsSync(f.tree("unfinished")));
	assert.equal(f.git(f.root, "rev-parse", "refs/heads/codex/example"), tip);
	f.git(f.root, "worktree", "add", target, "codex/example");
	f.run("cleanup");
	assert.ok(existsSync(f.tree("unfinished")));
	assert.ok(existsSync(target), "a recreated worktree belongs to its new owner");
});

test("an explicit worktree opt-out keeps the task in the current checkout", (t) => {
	const f = fixture(t);
	const previous = f.git(f.root, "worktree", "list", "--porcelain");
	f.run("start", "example", "bugfix", "Local task", "--worktree", "off");
	assert.equal(existsSync(f.tree("example")), false);
	assert.equal(f.git(f.root, "worktree", "list", "--porcelain"), previous);
	assert.match(f.run("status", "example"), /stage: diagnose/);
});

test("a failed roadmap transition releases the fresh tree and allows retry", (t) => {
	const f = fixture(t);
	mkdirSync(join(f.root, ".work"), { recursive: true });
	const lock = join(f.root, ".work/roadmap.lock");
	writeFileSync(lock, "busy");
	const start = ["start", "first-scenario", "feature", "Deliver the first scenario"];
	assert.equal(f.tryRun(...start).status, 1);
	assert.equal(existsSync(f.tree("first-scenario")), false);
	assert.equal(readFileSync(lock, "utf8"), "busy");
	rmSync(lock);
	f.run(...start);
	assert.ok(existsSync(f.tree("first-scenario")));
});
