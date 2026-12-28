import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { parse } from "yaml";

function fixture(t, ids, legacy) {
	const cwd = mkdtempSync(join(tmpdir(), "acceptance-proof-"));
	t.after(() => rmSync(cwd, { force: true, recursive: true }));
	const project = join(cwd, "project");
	function run(status, ...args) {
		const gen = args[0] === "create";
		const command = legacy
			? [process.execPath, [gen ? resolve("scripts/broccoli.mjs") : ".agents/scripts/workflow.mjs", ...args]]
			: [native, [gen ? "generator" : "workflow", ...args]];
		const result = spawnSync(...command,
			{ cwd: gen ? cwd : project, encoding: "utf8" });
		const output = result.stdout + result.stderr;
		assert.equal(result.status, status, output);
		return output;
	}
	run(0, "create", "project");
	const put = (path, value) => writeFileSync(join(project, path), value);
	const read = path => readFileSync(join(project, path), "utf8");
	const state = id => parse(read(".work/" + id + ".yaml"));
	mkdirSync(join(project, "node_modules"));
	for (const name of ["yaml", "smol-toml"])
		symlinkSync(resolve("node_modules", name), join(project, "node_modules", name), "dir");
	put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
	put("package.json", JSON.stringify({ private: true, scripts: { "check:ci": "node simulate.mjs" } }));
	put("simulate.mjs", `import fs from "node:fs";
fs.appendFileSync(".work/runs","run\\n");
const passedTests = JSON.parse(fs.readFileSync("outcomes.json"));
const failed = fs.existsSync(".work/fail");
fs.appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE,JSON.stringify({name:"Cases",status:failed?"failed":"passed",diagnostic:failed?"Expected one saved item":undefined,durationMs:1,passedTests})+"\\n");
if(failed) process.exitCode = 1;`);
	put("ROADMAP.md", "## Now\n\n" + ids.map(id => "- \`"+id+"\` Check result").join("\n") + "\n\n## Next\n\n## Later\n\n## Ideas\n\n## Done\n");
	for (const id of ids) {
		mkdirSync(join(project, "changes", id), { recursive: true });
		put("changes/"+id+"/proposal.md", "## Goal\nSave\n## Why\nPersist\n## Approach\nWrite\n### Scenario: Save\nReload title\n");
		put("changes/"+id+"/design.md", "[Proposal](proposal.md)\nWrite once.\n");
		run(0, "start", id, "feature", "Save title", "--mode", "solo", "--worktree", "off");
		for (const stage of ["discovery", "requirements", "design", "implement"]) run(0, "pass", id, stage);
	}
	return { project, run, state, put, read };
}

function shared(t, legacy) {
	const ids = ["miss", "green", "also"];
	const { run, state, put, read } = fixture(t, ids, legacy);
	put("outcomes.json", JSON.stringify(["[green] Save","[also] Save"]));
	const batch = JSON.stringify(ids.map(id => ({ id, note: "Save and reopen" })));
	assert.match(run(1, "batch", batch), /Missing passing tests/);
	assert.equal(read(".work/runs"), "run\n");
	assert.equal(state("miss").status, "blocked");
	run(1, "pass", "miss", "Bypass");
	for (const id of ids.slice(1)) {
		assert.equal(state(id).history.at(-1).sharedFrom, "miss");
		run(0, "pass", id, "Reviewed");
		assert.equal(state(id).status, "done");
	}
	assert.match(read("ROADMAP.md"), /## Now\s+- .miss./);
}

function preserve(t, legacy) {
	const { project, run, state, put } = fixture(t, ["trial"], legacy);
	put("outcomes.json", '["[trial] Save"]');
	put("save.test.js", "assert.equal(actual, 1)");
	put(".work/fail", "");
	run(1, "verify", "trial", "Initial assertion");
	rmSync(join(project, ".work/fail"));
	put("save.test.js", "assert.equal(items.length, 1)");
	run(0, "resume", "trial", "Correct observation");
	assert.match(run(1, "verify", "trial", "Retry"), /expectation-change/);
	const retry = ["verify", "trial", "Retry", "--expectation-change", "Check the number of saved items"];
	assert.match(run(1, ...retry), /reviewer/);
	run(0, "work", "trial", "second", "reviewer", "Check intended result");
	run(0, "finish", "trial", "second", "requirements-preserved A single saved item still required");
	run(0, ...retry);
	const event = state("trial").history.at(-1);
	assert.equal(event.expectationChange.reviewer, "second");
	assert.deepEqual(event.expectationChange.original.failures, ["Cases"]);
	assert.match(event.expectationChange.original.detail, /Expected one saved item/);
	assert.equal(event.verification.level, "full");
}

for (const [title, scenario] of [
	["Separate acceptance on shared CI", shared],
	["Preserve failed expectations", preserve],
]) {
	test("[acceptance-proof] " + title, t => scenario(t, false));
	test("JavaScript rollback: " + title, t => scenario(t, true));
}
