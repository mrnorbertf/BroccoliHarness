import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { adapt } from "../.agents/scripts/adaptive-runtime.mjs";
import { changedPaths, planFor } from "../.agents/scripts/verification-plan.mjs";

function stack(t, file, mergeUpstream = false) {
	const cwd = mkdtempSync(join(tmpdir(), "stacked-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const git = (...args) => execFileSync("git", ["-c", "user.name=Fixture", "-c",
		"user.email=test@example.invalid", "-c", "commit.gpgsign=false", ...args],
		{ cwd, encoding: "utf8", stdio: "pipe" }).trim();
	const put = (name, value) => writeFileSync(join(cwd, name), value);
	const commit = message => { git("add", "."); git("commit", "-qm", message); };
	git("init", "-qb", "main");
	for (const dir of [".agents/workflows", ".agents/stages", ".codex/agents"])
		cpSync(dir, join(cwd, dir), { recursive: true });
	put("package.json", JSON.stringify({ scripts: {
		"check:project": "node .agents/scripts/check-runner.mjs product check",
		"check:ci:project": "pnpm check:project && node .agents/scripts/check-runner.mjs product ci",
		"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
	} }));
	commit("initial");
	const verificationBase = git("rev-parse", "HEAD");
	const state = { verificationBase, worktree: { base: "refs/heads/main" }, inheritedPaths: {},
		change: "demo", goal: "Fix README spelling", history: [], route: "adaptive" };
	adapt(state, process.cwd(), {});
	git("switch", "-qc", "task");
	put(file, "task");
	commit("task");
	git("switch", "-q", "main");
	if (mergeUpstream) git("switch", "-qc", "upstream");
	put("permissions.js", "upstream");
	commit("upstream");
	if (mergeUpstream) {
		git("switch", "-q", "main");
		git("merge", "--no-ff", "-qm", "integrate upstream", "upstream");
	}
	git("switch", "-q", "task");
	git("rebase", "main");
	return { cwd, git, put, state, paths: () => changedPaths(cwd, verificationBase, state) };
}

test("[adaptive-execution] Rebase preserves owned scope and verifies the composed change", t => {
	const { cwd, git, put, state, paths } = stack(t, "component.js");
	state.scope = ["web"];
	assert.deepEqual(paths(), ["component.js"]);
	const plan = planFor(state, cwd);
	assert.equal(plan.level, "full");
	assert.equal(plan.missingImplementation, false);
	assert.deepEqual(plan.files, ["component.js", "permissions.js"]);
	put("permissions.js", "overlap");
	git("add", "permissions.js");
	put("component.js", "unstaged");
	put("extra.js", "untracked");
	assert.deepEqual(paths(), ["component.js", "extra.js", "permissions.js"]);
	git("restore", "--staged", "permissions.js");
	assert.ok(paths().includes("permissions.js"));
	// Undo an upstream addition. The composed diff no longer lists this file.
	git("rm", "-f", "permissions.js");
	assert.ok(paths().includes("permissions.js"));
	assert.equal(planFor(state, cwd).level, "full");
});

test("[adaptive-execution] Rebase excludes changes inherited from the upstream workflow", t => {
	const { cwd, git, state, paths } = stack(t, "README.md", true);
	assert.deepEqual(paths(), ["README.md"]);
	assert.equal(adapt(state, cwd), false);
	assert.equal(planFor({ ...state, scope: ["web"] }, cwd).missingImplementation, true);
	assert.equal(planFor(state, cwd).level, "full");
	git("switch", "-q", "main");
	git("commit", "--allow-empty", "-qm", "next");
	git("switch", "-q", "task");
	assert.deepEqual(paths(), ["README.md"]);
	git("branch", "-D", "main");
	assert.ok(paths().includes("permissions.js"));
	assert.equal(planFor(state, cwd).level, "full");
});

test("Merges inside the task retain conservative scope after rebase", t => {
	const { cwd, git, state, paths } = stack(t, "README.md");
	git("switch", "-qc", "side");
	git("commit", "--allow-empty", "-qm", "side");
	git("switch", "-q", "task");
	git("merge", "--no-ff", "-qm", "merge side", "side");
	assert.ok(paths().includes("permissions.js"));
	assert.equal(planFor(state, cwd).level, "full");
});
