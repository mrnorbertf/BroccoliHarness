import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { parseAdoption, preserveChecks, readAdoption } from "../.agents/scripts/adopted.mjs";
import { applicationRequired } from "../.agents/scripts/application-proof.mjs";
import { preflight } from "../.agents/scripts/preflight.mjs";
import { verifyCandidate } from "../.agents/scripts/verify-candidate.mjs";

function project(t) {
	const cwd = realpathSync(mkdtempSync(join(tmpdir(), "adopt-checks-")));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const git = (...args) => execFileSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.test",
		"-c", "core.hooksPath=/dev/null", "-c", "commit.gpgSign=false", ...args], { cwd, encoding: "utf8", stdio: "pipe" }).trim();
	git("init", "-b", "main");
	mkdirSync(join(cwd, ".broccoli"));
	const put = (path, body) => writeFileSync(join(cwd, path), body);
	const configure = (manager, checks) => put(".broccoli/adoption.json", JSON.stringify({ version: 1, manager, checks }));
	const commit = () => {
		git("add", "-A");
		git("commit", "-m", "Candidate");
		return git("rev-parse", "HEAD");
	};
	function verify(base = git("rev-parse", "HEAD"), adoptionBaseline) {
		const pre = preflight({ cwd });
		assert.ok(!pre.problems.length, pre.problems.join(" "));
		const steps = [];
		const initial = process.cwd();
		process.chdir(cwd);
		try {
			const revision = path => execFileSync("git", ["rev-parse", "HEAD"], { cwd: path, encoding: "utf8" }).trim();
			return { steps, result: verifyCandidate({
				env: { ...pre.env, BROCCOLI_SCENARIO_ID: "existing" }, revision, sha: revision(cwd),
				plan: { project: "adopted", level: "full" },
				state: { verificationBase: base, adoptionBaseline }, steps,
			}) };
		} finally {
			process.chdir(initial);
		}
	}
	return { cwd, configure, put, commit, verify };
}

test("adopted native tests run in a disposable candidate and report Node scenarios", t => {
	const { cwd, configure, put, commit, verify } = project(t);
	configure("npm", [["npm", "run", "test"], ["npm", "run", "lint"]]);
	put("package.json", JSON.stringify({ scripts: {
		test: "node --test smoke.test.mjs", lint: "node --check smoke.test.mjs",
	} }));
	put("smoke.test.mjs", `import { writeFileSync } from "node:fs";
		import { test } from "node:test";
		test("[existing] Saves a project", () => writeFileSync("created-in-test", "isolated"));`);
	const base = commit();
	const { steps, result } = verify();
	assert.equal(result.kind, "passed");
	assert.equal(result.isolated, true);
	assert.deepEqual(steps.find(step => step.name === "npm run test").passedTests, ["[existing] Saves a project"]);
	assert.ok(!existsSync(join(cwd, "created-in-test")));
	configure("npm", [["npm", "run", "test"]]);
	commit();
	assert.match(verify(base).result.detail, /removed or changed baseline adopted checks/);
});

test("adopted Node and unittest suites cannot pass without tests", t => {
	const { configure, put, commit, verify } = project(t);
	configure("npm", [["npm", "run", "test"]]);
	put("package.json", JSON.stringify({ scripts: { test: "node --test smoke.test.mjs" } }));
	put("smoke.test.mjs", "// no declared Node tests");
	commit();
	// Node counts a selected empty file as one wrapping subtest. Require a
	// passing result from an actual test, not that wrapper.
	assert.equal(verify().result.kind, "failed");
	if (spawnSync("python3", ["--version"]).status === 0) {
		configure("python", [["python3", "-m", "unittest", "discover"]]);
		commit();
		assert.equal(verify().result.kind, "failed");
	}
});

test("an empty or invalid adoption profile cannot silently verify", t => {
	const { cwd, configure } = project(t);
	configure("none", []);
	assert.match(preflight({ cwd }).problems.join(), /No native checks/);
	assert.throws(() => parseAdoption('{"version":1,"manager":"npm","checks":[["sh","-c","true"]]}'));
	const profile = parseAdoption(readFileSync(join(cwd, ".broccoli/adoption.json"), "utf8"));
	assert.throws(() => preserveChecks(profile), /baseline/);
});

test("task-start adopted commands remain required before committing the adoption", t => {
	const { cwd, put, configure, commit, verify } = project(t);
	put("package.json", JSON.stringify({ scripts: { lint: "node --version", check: "node --version", start: "node server.mjs" } }));
	const base = commit();
	configure("npm", [["npm", "run", "check"], ["npm", "run", "lint"]]);
	const adoptionBaseline = readAdoption(cwd);
	assert.equal(applicationRequired({
		cwd, state: { change: "existing" }, plan: { project: "adopted", files: ["package.json"] },
	}), true);
	configure("npm", [["npm", "run", "lint"]]);
	commit();
	assert.match(verify(base, adoptionBaseline).result.detail, /removed or changed baseline adopted checks/);
});
