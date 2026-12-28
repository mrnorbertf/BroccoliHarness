import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const generator = fileURLToPath(new URL("../scripts/broccoli.mjs", import.meta.url));
const workflow = fileURLToPath(new URL("../.agents/scripts/workflow.mjs", import.meta.url));
const roadmap = fileURLToPath(new URL("../.agents/scripts/roadmap.mjs", import.meta.url));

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

function complete(f, id, { checkStale = false, commit = true } = {}) {
	const target = f.tree(id);
	writeFileSync(join(target, "task.txt"), "verified");
	if (commit) {
		f.git(target, "add", "task.txt");
		f.git(target, "commit", "-m", "Implement task");
	}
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
	const tip = complete(f, "example", { checkStale: true });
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

const dependencyRoadmap = `# Roadmap

## Now

## Next

- \`dependent\` (after prerequisite) Extend the first task.
- \`indirect\` (after manual) Extend a transitive task.
- \`prerequisite\` Create task.txt.

## Later

## Ideas

## Done

- \`manual\` (after prerequisite) Review the result.
`;

function pendingPrerequisite(f) {
	assert.match(checked(f.root, process.execPath, [roadmap, "next"]), /No available goals in Next/);
	assert.match(checked(f.root, process.execPath, [roadmap, "status"]), /awaiting integration.*prerequisite/);
	for (const [id, flags] of [["dependent", []], ["indirect", ["--worktree", "off"]]]) {
		const original = readFileSync(join(f.root, "ROADMAP.md"), "utf8");
		const result = f.tryRun("start", id, "bugfix", "Extend task.txt", ...flags);
		assert.equal(result.status, 1, result.stderr + result.stdout);
		assert.match(result.stderr, /integrat.*prerequisite/i);
		assert.equal(existsSync(join(f.root, ".work", id + ".yaml")), false);
		assert.equal(existsSync(f.tree(id)), false);
		assert.equal(readFileSync(join(f.root, "ROADMAP.md"), "utf8"), original);
	}
}

test("accepted commit gates direct and indirect dependents until available in HEAD", (t) => {
	const f = fixture(t);
	writeFileSync(join(f.root, "ROADMAP.md"), dependencyRoadmap);
	f.run("start", "prerequisite", "bugfix", "Create task.txt");
	const tip = complete(f, "prerequisite");
	pendingPrerequisite(f);

	f.run("merge", "prerequisite");
	assert.match(checked(f.root, process.execPath, [roadmap, "next"]), /Next up · dependent/);
	f.run("start", "dependent", "bugfix", "Extend task.txt");
	assert.equal(f.git(f.tree("dependent"), "rev-parse", "HEAD"), tip);
	assert.equal(readFileSync(join(f.tree("dependent"), "task.txt"), "utf8"), "verified");
	f.run("start", "indirect", "bugfix", "Extend task.txt", "--worktree", "off");
	assert.equal(readFileSync(join(f.root, "task.txt"), "utf8"), "verified");
});

test("dirty acceptance does not unblock dependents even when its HEAD is integrated", (t) => {
	const f = fixture(t);
	writeFileSync(join(f.root, "ROADMAP.md"), dependencyRoadmap);
	f.run("start", "prerequisite", "bugfix", "Create task.txt");
	assert.equal(complete(f, "prerequisite", { commit: false }), f.git(f.root, "rev-parse", "HEAD"));
	pendingPrerequisite(f);
});

test("[legacy-acceptance] reverify an old delivery in a new tree and resume existing edits", t => {
	const f = fixture(t);
	// Load the generated runtime itself, including its managed import graph.
	symlinkSync(fileURLToPath(new URL("../node_modules", import.meta.url)), join(f.root, "node_modules"), "dir");
	const runtime = join(f.root, ".agents/scripts/workflow.mjs");
	f.run = (...args) => checked(f.root, process.execPath, [runtime, ...args]);
	f.tryRun = (...args) => invoke(f.root, process.execPath, [runtime, ...args]);
	const file = id => join(f.root, ".work", id + ".yaml");
	mkdirSync(join(f.root, ".work"), {recursive:true});
	const previous = {version:1, mode:"solo", route:"bugfix", history:[], revision:"previous"};
	const save = (change, fields) => writeFileSync(file(change), JSON.stringify({...previous, change, ...fields}));
	save("old", {status:"done", stage:"deliver", worktree:{base:"refs/heads/main",attempt:1,token:"old"}});
	save("research", {status:"done", stage:"findings", route:"research"});
	const map = join(f.root, "ROADMAP.md");
	writeFileSync(map, readFileSync(map, "utf8").replace("## Done", "## Done\n\n- `research` Old findings"));
	save("interface", {status:"done", stage:"deliver", scope:["ui"]});
	f.run("start", "draft", "bugfix", "Recover interrupted work");
	f.run("block", "draft", "Missing prerequisite");
	const draft = join(f.tree("draft"), "draft.txt");
	writeFileSync(draft, "unsaved changes");
	writeFileSync(file("draft"), readFileSync(file("draft"),"utf8").replace(/^acceptanceVersion: 1\n/m,""));
	f.run("start", "current", "bugfix", "Current protocol");
	save("notes", {status:"done", stage:"findings", route:"research"});
	const debt = JSON.parse(f.run("migrate"));
	assert.deepEqual(debt.map(item => item.id), ["draft","interface","old","research"]);
	assert.equal(f.tryRun("migrate").status, 1);
	assert.equal(f.tryRun("reverify", "current", "Cannot demote new work").status, 1);
	assert.match(f.run("status", "old"), /Legacy/);
	assert.equal(f.tryRun("merge", "old").status, 1);
	assert.match(f.run("resume", "draft", "Prerequisite restored"), /active diagnose/);
	assert.equal(readFileSync(draft, "utf8"), "unsaved changes");
	assert.match(f.run("reverify", "interface", "Missing visual evidence"), /active design/);
	assert.equal(f.tryRun("pass", "interface", "No visual plan").status, 1);
	assert.match(f.run("reverify", "old", "Recheck current outcome"), /active verify/);
	assert.equal(f.git(f.tree("old"), "branch", "--show-current"), "codex/old-2");
	assert.equal(f.tryRun("pass", "old", "Cannot skip verification").status, 1);
	assert.match(f.run("reverify", "research", "Update findings"), /active findings/);
	assert.match(readFileSync(map,"utf8"), /## Now\s+- `research`/);
	assert.deepEqual(JSON.parse(f.run("debt")), []);
	writeFileSync(join(f.tree("old"), "task.txt"), "verified");
	f.run("verify", "old", "Fresh candidate passes");
	assert.match(f.run("pass", "old", "Delivered after verification"), /done deliver/);
	f.run("start", "another", "bugfix", "New work still starts");
});
