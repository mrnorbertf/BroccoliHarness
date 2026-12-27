import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { completionIssue } from "./roadmap.mjs";
import { ensure, loadTask, taskIds } from "./tasks.mjs";

const location = state => resolve(".work/trees", state.change);
const branch = state => "codex/" + state.change +
	(state.worktree.attempt > 1 ? "-" + state.worktree.attempt : "");
const git = (cwd, ...args) => execFileSync("git", args, {
	cwd, encoding: "utf8", stdio: "pipe", maxBuffer: 64 * 1024 ** 2,
}).trimEnd();

function probe(cwd, ...args) {
	try { return git(cwd, ...args); }
	catch { return null; }
}

// The same Git admin path can be reused after manual removal and recreation.
const marker = path => join(git(path, "rev-parse", "--absolute-git-dir"), "broccoli-task");

function ownedPath(state) {
	const path = location(state);
	ensure(realpathSync(path) === path &&
		realpathSync(git(path, "rev-parse", "--show-toplevel")) === path &&
		git(path, "rev-parse", "--path-format=absolute", "--git-common-dir") ===
			git(".", "rev-parse", "--path-format=absolute", "--git-common-dir") &&
		readFileSync(marker(path), "utf8") === state.worktree.token &&
		git(path, "symbolic-ref", "HEAD") === "refs/heads/" + branch(state),
		"Check the registered task worktree and branch for " + state.change);
	return path;
}

export function createTree(state) {
	if (state.route === "research") return;
	const root = probe(".", "rev-parse", "--show-toplevel");
	const base = probe(".", "symbolic-ref", "-q", "HEAD");
	const start = probe(".", "rev-parse", "--verify", "HEAD");
	if (!root || realpathSync(root) !== process.cwd() || !base || !start) return;
	ensure(base.startsWith("refs/heads/"), "Start from a local branch");
	mkdirSync(".work", { recursive: true });
	ensure(lstatSync(".work").isDirectory(), "Expected a local .work directory");
	mkdirSync(".work/trees", { recursive: true });
	ensure(lstatSync(".work/trees").isDirectory(), "Expected a local worktree directory");
	const path = location(state);
	ensure(!lstatSync(path, { throwIfNoEntry: false }), "Worktree path already exists");
	git(".", "check-ignore", "-q", "--", ".work/trees/" + state.change);
	state.worktree = { base, token: randomUUID(), attempt: (state.worktree?.attempt ?? 0) + 1 };
	if (git(".", "status", "--porcelain"))
		console.log("Starting from HEAD. Uncommitted changes stay in the initiating checkout.");
	git(".", "worktree", "add", "-b", branch(state), path, start);
	writeFileSync(marker(path), state.worktree.token, { flag: "wx", mode: 0o600 });
	// Roll back only our own, still pristine checkout if the checkpoint cannot be saved.
	return () => {
		if (git(ownedPath(state), "rev-parse", "HEAD") !== start || !clean(path))
			throw new Error("Preserved changed worktree at " + path);
		git(".", "worktree", "remove", path);
		git(".", "update-ref", "-d", "refs/heads/" + branch(state), start);
	};
}

export function taskDirectory(state, quiet = false) {
	if (!state.worktree) return process.cwd();
	const path = ownedPath(state);
	if (!quiet) console.log("Task worktree:", path, "·", branch(state));
	return path;
}

function clean(path) {
	// Assume-unchanged and skip-worktree entries can hide local edits from Git status.
	if (git(path, "ls-files", "-v", "-z").split("\0").some(entry => /^[a-zS] /.test(entry))) return false;
	if (git(path, "status", "--porcelain", "--untracked-files=all")) return false;
	// Git worktree remove also deletes ignored files. Preserve private data and local evidence.
	const ignored = git(path, "ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z");
	return ignored.split("\0").every(name => !name ||
		/(^|\/)(node_modules|target|dist|test-results|playwright-report)\/$/.test(name));
}

export function cleanupTree(state, merge = false, verifyFull) {
	if (merge) ensure(state.worktree && state.status === "done", "Complete the managed task before merging");
	if (!state.worktree || state.status !== "done" || !existsSync(location(state))) {
		ensure(!merge, "No managed worktree to merge");
		return;
	}
	const issue = completionIssue(state);
	ensure(!issue, "Cannot merge or clean up " + state.change + " — " + issue);
	const path = ownedPath(state);
	const { base } = state.worktree;
	ensure(base.startsWith("refs/heads/"), "Expected a local base branch");
	const tip = git(path, "rev-parse", "HEAD");
	if (!clean(path)) {
		ensure(!merge, "Save local changes before merging");
		return console.log("Kept worktree with local files:", path);
	}
	if (merge) {
		ensure(git(".", "symbolic-ref", "HEAD") === base, "Switch to the original base branch");
		const last = state.history.findLast(item => item.action === "verify");
		ensure(last?.revision === tip,
			"Commit changes before verification and verify the final commit before merging");
		if (last.verification?.level === "focused") {
			ensure(verifyFull && verifyFull(path, tip), "Full CI must pass before merging");
			ensure(git(".", "symbolic-ref", "HEAD") === base &&
				git(ownedPath(state), "rev-parse", "HEAD") === tip && clean(path),
				"Base branch or task changed during integration checks");
		}
		git(".", "merge", "--ff-only", "--no-overwrite-ignore", tip);
	}
	if (probe(".", "merge-base", "--is-ancestor", tip, base) === null)
		return console.log("Kept worktree pending merge:", path);
	ensure(git(ownedPath(state), "rev-parse", "HEAD") === tip && clean(path), "Task changed. Retry cleanup");
	git(".", "worktree", "remove", path);
	console.log("Removed merged worktree:", path);
}

export function sweepTrees() {
	for (const id of taskIds()) {
		if (!existsSync(location({ change: id }))) continue;
		try { cleanupTree(loadTask(id)); }
		catch (error) { console.warn("Kept task worktree:", id, error.message); }
	}
}
