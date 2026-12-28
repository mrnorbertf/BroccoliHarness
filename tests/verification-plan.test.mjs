import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { changedPaths, implementationBaseline, planFor } from "../.agents/scripts/verification-plan.mjs";

test("diff includes task commits, both sides of moves, staged, working and new files", t => {
	const cwd = mkdtempSync(join(tmpdir(), "check-plan-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const git = (...args) => execFileSync("git", ["-c", "user.name=Test",
		"-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" }).trim();
	const put = name => writeFileSync(join(cwd, name), "data");
	git("init", "-q");
	writeFileSync(join(cwd, "package.json"), JSON.stringify({
		name: "broccoli-product",
		scripts: {
			"check:project": "node .agents/scripts/check-runner.mjs product check",
			"check:ci:project": "pnpm check:project && node .agents/scripts/check-runner.mjs product ci",
			"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
		},
	}));
	put("Cargo.lock");
	git("add", ".");
	git("commit", "-qm", "baseline");
	const base = git("rev-parse", "HEAD");
	const state = { change: "docs", verificationBase: base };
	const web = { ...state, scope: ["web", "ui"] };
	assert.equal(planFor(web, cwd).missingImplementation, true);
	mkdirSync(join(cwd, "docs"));
	put("docs/screenshot.png");
	assert.equal(planFor(web, cwd).missingImplementation, true);
	rmSync(join(cwd, "docs/screenshot.png"));
	put("README.md");
	assert.equal(planFor(web, cwd).missingImplementation, true);
	assert.equal(planFor(state, cwd).missingImplementation, false);
	assert.equal(planFor({ ...web, verificationBase: undefined }, cwd).missingImplementation, false);
	assert.equal(planFor(state, cwd).level, "focused");
	assert.equal(planFor(state, cwd, true).level, "full");
	assert.equal(planFor({ ...state, roles: ["release"] }, cwd).level, "full");
	assert.equal(planFor({ ...state, scope: ["api"] }, cwd).level, "full");
	assert.equal(planFor({ change: "legacy" }, cwd).level, "full");
	// Workspace can start an unscoped docs task on top of earlier accepted edits.
	mkdirSync(join(cwd, "apps"));
	put("apps/example.ts");
	const docs = { ...state, scenarios: [], implementationBaseline: implementationBaseline(cwd, base) };
	writeFileSync(join(cwd, "README.md"), "New notes");
	assert.equal(planFor(docs, cwd).scenarios, undefined);
	writeFileSync(join(cwd, "apps/example.ts"), "New behavior");
	assert.deepEqual(planFor(docs, cwd).scenarios, []);
	assert.equal(planFor(state, cwd).scenarios, undefined, "legacy task");
	rmSync(join(cwd, "apps/example.ts"));
	writeFileSync(join(cwd, "Cargo.lock"), "temporary edit");
	git("add", "Cargo.lock");
	put("Cargo.lock");
	assert.equal(planFor(web, cwd).missingImplementation, true);
	git("restore", "--staged", "Cargo.lock");
	rmSync(join(cwd, "README.md"));
	git("mv", "Cargo.lock", "README.md");
	assert.equal(planFor(web, cwd).missingImplementation, false);
	git("commit", "-qm", "move");
	put("staged");
	git("add", ".");
	put("new file");
	rmSync(join(cwd, "README.md"));
	assert.deepEqual(changedPaths(cwd, base).sort(), ["Cargo.lock", "README.md", "new file", "staged"]);
	assert.equal(changedPaths(cwd, "missing"), null);
});
