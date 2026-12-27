import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkBatches, requiredFullChecks, validateChecks } from "../.agents/scripts/check-inventory.mjs";
import { standardProject } from "../.agents/scripts/verification-plan.mjs";
import { verifyCandidate } from "../.agents/scripts/verify-candidate.mjs";

function fixture(t, npm = false) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-check-extension-"));
	t.after(() => rmSync(cwd, { force: true, recursive: true }));
	const put = (path, data) => writeFileSync(join(cwd, path), JSON.stringify(data));
	const pkg = {
		packageManager: npm ? "npm@11.16.0" : "pnpm@11.25.0",
		scripts: {
			"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
			"check:project": "node .agents/scripts/check-runner.mjs product check",
			"check:ci:project": (npm ? "" : "pnpm check:project && ") + "node .agents/scripts/check-runner.mjs product ci",
			"artifacts:validate": "validate", roadmap: "roadmap", plan: "plan", workflow: "workflow",
			test: "test", lint: "lint", build: "build",
		},
	};
	put("package.json", pkg);
	mkdirSync(join(cwd, ".broccoli"));
	const save = profile => put(".broccoli/checks.json", profile);
	return { cwd, pkg, save, put };
}

test("[extension-layer] Extend generated checks without replacing core gates", t => {
	const { cwd, save } = fixture(t);
	const original = requiredFullChecks("product", cwd, {});
	save({ check: ["lint"], ci: ["test"] });
	validateChecks(cwd);
	const inventory = requiredFullChecks("product", cwd, {});
	assert.deepEqual(inventory.filter(name => original.includes(name)), original);
	assert.equal(inventory.length, original.length + 2);
	for (const [mode, script] of [["check", "lint"], ["ci", "test"]]) {
		const last = checkBatches("product", mode, [], cwd, {}).flat(2).at(-1);
		assert.equal(last.file, "pnpm");
		assert.deepEqual(last.args, ["run", script]);
		assert.ok(inventory.includes(last.name));
	}
	for (const profile of [{ check: ["absent"] }, { ci: ["check:ci"] },
		{ test: ["lint"] }, { check: ["lint"], ci: ["lint"] }, { ci: ["--help"] }]) {
		save(profile);
		assert.throws(() => validateChecks(cwd));
	}
});

test("[extension-layer] Resolve npm checks from project data only", t => {
	const { cwd, save, pkg, put } = fixture(t, true);
	const profile = {
		check: [[["lint"]]], ci: [[["lint"], ["test"]]], focused: { web: ["build"] },
		reporters: { test: "vitest" }, requireUnset: ["ONLY_FILE"],
	};
	save(profile);
	assert.equal(standardProject(pkg), "product");
	validateChecks(cwd);
	assert.deepEqual(requiredFullChecks("product", cwd, {}), ["Artifacts", "Roadmap", "lint", "test"]);
	assert.throws(() => checkBatches("product", "ci", [], cwd, { ONLY_FILE: "x" }), /unset/);
	assert.ok(checkBatches("product", "focused", ["web"], cwd, {}).flat(2).some(step => step.name === "build"));
	for (const change of [{ ci: [] }, { check: [[["unknown"]]] }, { ci: [[["check:project"]]] },
		{ quick: { web: ["missing"] } }, { focused: { typo: ["lint"] } }, { requireUnset: "A" },
		{ reporters: { lint: "unknown" } }, { ignored: true }]) {
		save({ ...profile, ...change });
		assert.throws(() => validateChecks(cwd));
	}
	save(profile);
	put("package.json", { ...pkg, broccoliChecks: profile });
	assert.throws(() => validateChecks(cwd), /both/);
});

test("[extension-layer] Reject links to checks outside the project", t => {
	const { cwd } = fixture(t);
	symlinkSync("../package.json", join(cwd, ".broccoli/checks.json"));
	assert.throws(() => validateChecks(cwd), /checks.json/);
	rmSync(join(cwd, ".broccoli"), { recursive: true });
	symlinkSync(tmpdir(), join(cwd, ".broccoli"));
	assert.throws(() => validateChecks(cwd), /\.broccoli/);
});

test("[extension-layer] Preserve baseline check evidence when an extension drops a gate", t => {
	const { cwd, save } = fixture(t, true);
	const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
	save({ check: [[["lint"]]], ci: [[["lint", "test"]]] });
	git("init", "-q");
	git("add", "package.json", ".broccoli/checks.json");
	git("-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-qm", "fixture");
	const state = { verificationBase: git("rev-parse", "HEAD") };
	save({ check: [[["lint"]]], ci: [[["lint"]]] });
	writeFileSync(join(cwd, "npm"), `#!/bin/sh
if [ "$*" = "ci --no-audit --no-fund" ]; then exit 0; fi
for name in Artifacts Roadmap lint; do
  echo "{\\"name\\":\\"$name\\",\\"durationMs\\":1,\\"status\\":\\"passed\\"}"
done > "$BROCCOLI_CHECK_TIMINGS_FILE"
`, { mode: 0o755 });
	const before = process.cwd();
	try {
		process.chdir(cwd);
		const verify = () => verifyCandidate({
			env: { ...process.env, PATH: cwd + ":" + process.env.PATH },
			state, revision: () => "fixed", sha: "fixed",
		});
		const result = verify();
		assert.equal(result.kind, "failed");
		assert.match(result.detail, /Missing passing CI results for test/);
		save({ check: [[["lint"]]], ci: [[["lint", "test", "build"]]] });
		assert.match(verify().detail, /Missing passing CI results for test, build/);
		rmSync(join(cwd, ".broccoli/checks.json"));
		assert.throws(() => validateChecks(cwd), /Missing .broccoli/);
		assert.equal(verify().kind, "failed");
	} finally { process.chdir(before); }
});

test("upgrading a project with an older package runs the managed artifact validator", t => {
	for (const npm of [false, true]) {
		const { cwd, pkg, put, save } = fixture(t, npm);
		delete pkg.scripts["artifacts:validate"];
		pkg.scripts["spec:validate"] = "exit 1";
		put("package.json", pkg);
		if (npm) save({ check: [[["lint"]]], ci: [[["test"]]] });
		validateChecks(cwd);
		for (const mode of ["check", "quick", "focused"]) {
			const gate = checkBatches("product", mode, mode === "focused" ? ["docs"] : [], cwd, {}).flat(2)[0];
			assert.deepEqual(gate, { name: "Artifacts", file: process.execPath,
				args: [".agents/scripts/artifacts.mjs", "validate"] });
		}
	}
});
