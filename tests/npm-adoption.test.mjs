import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkBatches, requiredFullChecks } from "../.agents/scripts/check-inventory.mjs";
import { preflight } from "../.agents/scripts/preflight.mjs";
import { standardProject } from "../.agents/scripts/verification-plan.mjs";
import { verifyCandidate } from "../.agents/scripts/verify-candidate.mjs";

function project(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-npm-"));
	t.after(() => rmSync(cwd, { force: true, recursive: true }));
	const runner = "node .agents/scripts/check-runner.mjs product ";
	const pkg = {
		packageManager: "npm@11.16.0",
		scripts: {
			"check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
			"check:project": runner + "check",
			"check:ci:project": runner + "ci",
			"artifacts:validate": "validate", roadmap: "roadmap", plan: "plan", workflow: "workflow",
			test: "vitest run", build: "build", browser: "playwright test",
		},
		broccoliChecks: {
			check: [[["test"]]],
			ci: [[["test"], ["build"]], [["browser"]]],
			reporters: { test: "vitest", browser: "playwright" },
			focused: { web: ["build"], browser: ["browser"] },
			quick: { web: ["build"] },
			requireUnset: ["ONLY_FILE"],
		},
	};
	const save = () => writeFileSync(join(cwd, "package.json"), JSON.stringify(pkg));
	save();
	return { cwd, pkg, save };
}

test("npm products declare their gates and use the pinned toolchain without Cargo", t => {
	const { cwd, pkg, save } = project(t);
	assert.equal(standardProject(pkg), "product");
	writeFileSync(join(cwd, "npm"), "#!/bin/sh\necho 11.16.0\n", { mode: 0o755 });
	assert.deepEqual(preflight({ cwd, env: { PATH: cwd } }).problems, []);
	const checks = requiredFullChecks("product", cwd, {});
	assert.deepEqual(checks, ["Artifacts", "Roadmap", "test", "build", "browser"]);
	assert.throws(() => requiredFullChecks("product", cwd, { ONLY_FILE: "x" }), /unset/);
	const batches = checkBatches("product", "focused", ["web", "browser"], cwd, {});
	assert.deepEqual(batches.at(-1)[0][0], {
		name: "browser", file: "npm", args: ["run", "browser", "--"], testRunner: "playwright",
	});
	assert.equal(batches.at(-2)[0][0].name, "build");
	pkg.packageManager = "npm@11.15.0";
	pkg.broccoliChecks.ci = [[["unknown"]]];
	save();
	assert.match(preflight({ cwd, env: { PATH: cwd } }).problems[0], /11\.15\.0/);
	assert.throws(() => requiredFullChecks("product", cwd, {}), /Unknown npm check/);
});

test("npm verification runs frozen install and rejects gates omitted from the original profile", t => {
	const { cwd, pkg, save } = project(t);
	const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trim();
	git("init", "-q");
	git("add", "package.json");
	git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false",
		"commit", "-qm", "test");
	const state = { verificationBase: git("rev-parse", "HEAD") };
	pkg.broccoliChecks.ci = [[["test"]]];
	save();
	writeFileSync(join(cwd, "npm"), `#!/bin/sh
if [ "$*" = "ci --no-audit --no-fund" ]; then exit 0; fi
[ "$*" = "run check:ci" ] || exit 1
for name in Artifacts Roadmap test; do
  echo "{\\"name\\":\\"$name\\",\\"durationMs\\":1,\\"status\\":\\"passed\\"}"
done > "$BROCCOLI_CHECK_TIMINGS_FILE"
`, { mode: 0o755 });
	const steps = [];
	const prev = process.cwd();
	try {
		process.chdir(cwd);
		const result = verifyCandidate({
			env: { ...process.env, PATH: cwd + ":" + process.env.PATH },
			state, steps, revision: () => "fixed", sha: "fixed",
		});
		assert.equal(steps[0].name, "Frozen install");
		assert.equal(result.kind, "failed");
		assert.match(result.detail, /build, browser/);
	} finally { process.chdir(prev); }
});
