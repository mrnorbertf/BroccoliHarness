import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { changedPaths, inheritedPaths, planFor } from "../.agents/scripts/verification-plan.mjs";

function temporary(t) {
	const cwd = mkdtempSync(join(tmpdir(), "adaptive-verification-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	return cwd;
}

test("[adaptive-workflows] Separate inherited changes from task risk", t => {
	const cwd = temporary(t);
	const git = (...args) => execFileSync("git", ["-c", "user.name=Test",
		"-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" }).trim();
	const put = (file, text) => writeFileSync(join(cwd, file), text);
	git("init", "-q");
	put("auth.js", "original");
	put("package.json", JSON.stringify({ scripts: {
		"check:project": "node .agents/scripts/check-runner.mjs product check",
		"check:ci:project": "pnpm check:project && node .agents/scripts/check-runner.mjs product ci",
		"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
	} }));
	git("add", ".");
	git("commit", "-qm", "initial");
	const base = git("rev-parse", "HEAD");
	put("auth.js", "inherited");
	git("add", ".");
	put("other.js", "inherited");
	const state = { verificationBase: base, inheritedPaths: inheritedPaths(cwd, base), adaptive: {} };
	const risk = () => changedPaths(cwd, base, state);
	assert.deepEqual(risk(), []);
	const web = { ...state, scope: ["web"] };
	assert.equal(planFor(web, cwd).missingImplementation, true);
	put("README.md", "task");
	assert.deepEqual(risk(), ["README.md"]);
	assert.equal(planFor(state, cwd).level, "full");
	put("auth.js", "candidate");
	assert.equal(planFor(web, cwd).missingImplementation, false);
	assert.deepEqual(risk(), ["README.md", "auth.js"]);
	git("restore", "--staged", "--worktree", "auth.js");
	rmSync(join(cwd, "other.js"));
	assert.deepEqual(risk(), ["README.md", "auth.js", "other.js"]);
	assert.equal(planFor(state, cwd).level, "focused");
	assert.equal(planFor(state, cwd, true).level, "full");
	assert.equal(changedPaths(cwd, "0".repeat(40), state), null);
	git("switch", "-qc", "upstream-test");
	git("add", ".");
	git("commit", "-qm", "upstream");
	const upstream = git("rev-parse", "HEAD");
	git("switch", "-q", "-");
	assert.equal(changedPaths(cwd, upstream, state), null);
	git("merge", "-q", "--no-ff", "-m", "merge", upstream);
	assert.match(planFor(state, cwd).reason, /Merged/);
});

test("A cheap failure prevents focused builds and browser execution", t => {
	const cwd = temporary(t);
	const timings = join(cwd, "timings.jsonl");
	writeFileSync(join(cwd, "pnpm"), "#!/bin/sh\nexit 1\n", { mode: 0o755 });
	const result = spawnSync(native, ["check-runner", "product", "focused", "web", "browser"], {
		cwd, env: { PATH: cwd, BROCCOLI_CHECK_TIMINGS_FILE: timings }, encoding: "utf8",
	});
	assert.equal(result.status, 1, result.stderr);
	const names = readFileSync(timings, "utf8").trim().split("\n").map(line => JSON.parse(line).name);
	assert.deepEqual(names.sort(), ["Product profile", "Workflow rules"]);
});
