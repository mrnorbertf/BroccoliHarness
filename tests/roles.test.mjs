import { native } from "./native.mjs";
import { titleFixture } from "./title-fixture.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	existsSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { parse as parseToml } from "smol-toml";
import { parse } from "yaml";

function product(t) {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-roles-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const cwd = join(dir, "pilot");
	const create = spawnSync(
		native,
		["generator", "create", "pilot", "--out", cwd],
		{ encoding: "utf8" },
	);
	assert.equal(create.status, 0, create.stderr);
	function execute(script, expected, args) {
		const result = spawnSync(
			native,
			[script, ...args],
			{ cwd, encoding: "utf8" },
		);
		assert.equal(result.status, expected, result.stderr + result.stdout);
		return result.stdout + result.stderr;
	}
	const run = (...args) => execute("workflow", 0, args);
	const fail = (...args) => execute("workflow", 1, args);
	const read = (file) => readFileSync(join(cwd, file), "utf8");
	const write = (file, data) => writeFileSync(join(cwd, file), data);
	const finish = (role, agent = "lead") => {
		run("work", "demo", agent, role, "inputs");
		run("finish", "demo", agent, "evidence");
	};
	return { cwd, execute, run, fail, read, write, finish };
}

test("generated roles match the documented model and effort for every assignment", (t) => {
	const { read } = product(t);
	const guide = read("docs/agent-models.md");
	const { roles } = parse(read(".agents/role-sources.yaml"));
	for (const role of Object.keys(roles)) {
		const file = ".codex/agents/" + role + ".toml";
		const { model, model_reasoning_effort: effort } = parseToml(read(file));
		assert.equal(read(file), readFileSync(file, "utf8"));
		assert.ok(guide.includes(`| ${role} | \`${model}\` | \`${effort}\` |`), role);
	}
});

test("workflow selects specialist roles by scope and preserves primary owners", (t) => {
	const { run, fail } = product(t);
	const api = run("roles", "verify", "api,web");
	assert.match(api, /qa.toml/);
	assert.match(api, /contract.toml/);
	assert.match(api, /reviewer.toml/);
	assert.doesNotMatch(run("roles", "verify", "ui"), /contract.toml/);
	assert.match(run("roles", "diagnose"), /explorer.toml/);
	assert.match(run("roles", "compare", "mcp"), /contract.toml/);
	fail("roles", "invalid");
	fail("start", "demo", "feature", "test", "--roles", "qa");
	fail("start", "demo", "research", "test", "--roles", "release");
	fail("start", "demo", "feature", "test", "--roles", "contract,contract");
});

test("Solo can complete multiple explicit checks, stale or cancelled results block transitions", (t) => {
	const { run, fail, finish, cwd, read, write } = product(t);
	assert.equal(spawnSync("git", ["init", "-q"], { cwd }).status, 0);
	const pkg = JSON.parse(read("package.json"));
	// This fixture verifies assignment ordering, with no executable product.
	delete pkg.scripts.dev;
	delete pkg.scripts.api;
	pkg.scripts["check:ci"] = "node title-ci.mjs";
	titleFixture(cwd, 'test("[demo] Retry role is installed", async () => assert.ok((await import("node:fs")).existsSync(".codex/agents/reviewer.toml")));');
	write("package.json", JSON.stringify(pkg));
	run(
		"start",
		"demo",
		"bugfix",
		"retry",
		"--roles",
		"explorer,reviewer,contract,release",
		"--mode",
		"solo",
		"--scope",
		"api",
	);
	const advance = () => run("pass", "demo", "evidence");
	assert.match(fail("pass", "demo", "skip"), /explorer/);
	finish("explorer");
	advance();
	advance();
	advance();
	assert.match(run("status", "demo"), /required.*contract/);
	finish("reviewer");
	run("work", "demo", "lead", "contract", "review");
	run("cancel", "demo", "lead", "no result");
	assert.match(fail("verify", "demo", "skip"), /contract/);
	finish("contract");
	run("back", "demo", "verify", "repeat");
	assert.match(fail("verify", "demo", "old"), /reviewer|contract/);
	finish("contract");
	finish("reviewer");
	write("README.md", "different candidate");
	fail("verify", "demo", "stale");
	finish("contract");
	finish("reviewer");
	run("work", "demo", "lead", "qa", "checking");
	assert.match(fail("verify", "demo", "skip"), /finish/);
	run("finish", "demo", "lead", "tested");
	run("verify", "demo", "new evidence", "--manual", "Fixture review confirmed the retry contract");
	fail("reclassify", "demo", "too late");
	assert.match(fail("pass", "demo", "skip"), /release/);
	finish("release");
	assert.match(advance(), /done/);
});

test("Team needs both primary and additional agents on research and on resume", (t) => {
	const { run, fail, finish, cwd, write } = product(t);
	assert.equal(spawnSync("git", ["init", "-q"], { cwd }).status, 0);
	run(
		"start",
		"demo",
		"research",
		"compare",
		"--mode",
		"team",
		"--roles",
		"explorer,contract",
	);
	run("pass", "demo", "discovery");
	finish("analyst", "a");
	finish("explorer");
	assert.match(fail("pass", "demo", "only lead"), /explorer/);
	finish("explorer", "b");
	run("pass", "demo", "collected");
	finish("contract", "c");
	assert.match(fail("pass", "demo", "no owner"), /architect/);
	run("block", "demo", "wait");
	run("resume", "demo", "go");
	finish("architect", "d");
	assert.match(fail("pass", "demo", "stale"), /contract/);
	write("README.md", "new comparison");
	finish("contract", "c");
	assert.match(fail("pass", "demo", "stale owner"), /architect/);
	finish("architect", "d");
	run("pass", "demo", "compared");
	assert.match(run("pass", "demo", "recommendations"), /done/);
});

test("reclassify preserves the bugfix history and resets assignments at feature discovery", (t) => {
	const { run, fail, read, finish } = product(t);
	const state = () => parse(read(".work/demo.yaml"));
	run("start", "demo", "bugfix", "retry", "--scope", "api", "--mode", "team", "--roles", "explorer");
	run("block", "demo", "missing input");
	fail("reclassify", "demo", "blocked");
	run("resume", "demo", "ready");
	finish("explorer", "/root/map");
	run("work", "demo", "lead", "lead", "triage");
	assert.match(fail("reclassify", "demo", "still working"), /finish/);
	run("finish", "demo", "lead", "contract changes");
	const before = state();
	fail("reclassify", "demo", " ");
	run("reclassify", "demo", "new requirements");
	const after = state();
	for (const key of ["version", "change", "goal", "roles", "mode", "scope", "uiBaseline"])
		assert.deepEqual(after[key], before[key]);
	assert.deepEqual(after.history.slice(0, -1), before.history);
	assert.equal(after.history.at(-1).fromRoute, "bugfix");
	assert.equal(after.history.at(-1).toRoute, "feature");
	assert.equal(after.history.at(-1).result, "new requirements");
	assert.equal(after.route, "feature");
	assert.equal(after.stage, "discovery");
	fail("reclassify", "demo", "already feature");
	assert.match(fail("pass", "demo", "stale report"), /explorer/);
	finish("explorer", "/root/map");
	assert.match(run("pass", "demo", "new evidence"), /active requirements/);
});

