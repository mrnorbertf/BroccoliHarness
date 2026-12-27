import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
	cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
	rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, relative, resolve } from "node:path";
import test from "node:test";
import { parse } from "yaml";
import { loadProfile, plan } from "../.agents/scripts/profile.mjs";
import { route } from "../.agents/scripts/tasks.mjs";

const read = (path) => readFileSync(path, "utf8");
function scratch(t) {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-integrity-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	return dir;
}

test("generation copies only the manifest, even with local agent files", (t) => {
	const dir = scratch(t);
	for (const entry of ["scripts", "package.json", ".agents", ".codex", "docs", "templates"])
		cpSync(entry, join(dir, entry), {
			recursive: true,
			filter: (path) => !["node_modules", "dist", "target", "test-results", ".work"].includes(basename(path)),
		});
	symlinkSync(resolve("node_modules"), join(dir, "node_modules"), "dir");
	for (const path of [".agents/dashboard/dist", ".agents/.work"])
		mkdirSync(join(dir, path), { recursive: true });
	for (const file of [".agents/dashboard/dist/local.md", ".agents/.work/local.yaml", ".codex/agents/local.toml", ".agents/scripts/local.mjs"])
		writeFileSync(join(dir, file), "local");
	execFileSync(process.execPath, ["scripts/broccoli.mjs", "create", "pilot"], { cwd: dir });
	const output = readdirSync(join(dir, "pilot"), { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile())
		.map((entry) => relative(join(dir, "pilot"), join(entry.parentPath, entry.name)));
	const expected = read("templates/files.txt").trim().split("\n");
	assert.deepEqual(output.sort(), [...expected, "broccoli.yaml", ".agents/VERSION", ".agents/managed.json"].sort());
	const cwd = join(dir, "pilot");
	assert.equal(output.some(file => file.startsWith("openspec/")), false);
	for (const file of ["proposal.md", "design.md", "ux.md"])
		assert.ok(output.includes("changes/project-health/" + file));
	const check = () => execFileSync(process.execPath, [".agents/scripts/workflow.mjs", "check"], {
		cwd, stdio: "pipe",
	});
	const feature = join(cwd, ".agents/workflows/feature.yaml");
	writeFileSync(feature, read(feature).replace("  - implement\n", ""));
	assert.throws(check, /feature.*implement/);
});

test("reference workflows keep the documented stage order", () => {
	const expected = {
		feature: "discovery requirements design implement verify deliver",
		improvement: "discovery baseline design implement verify deliver",
		bugfix: "diagnose design implement verify deliver",
		research: "discovery collect compare findings",
	};
	const guide = read("docs/harness.md");
	for (const [name, steps] of Object.entries(expected)) {
		const stages = steps.split(" ");
		assert.deepEqual(route(name), stages);
		assert.ok(guide.includes(`| ${name} | ${stages.join(" → ")} |`), name);
	}
});

test("handoff example can be opened with workflow status", (t) => {
	const dir = scratch(t);
	const sample = read("docs/harness.md").split("```yaml\n")[1].split("\n```")[0];
	const task = parse(sample);
	mkdirSync(join(dir, ".work"));
	writeFileSync(join(dir, ".work", task.change + ".yaml"), sample);
	cpSync("ROADMAP.md", join(dir, "ROADMAP.md"));
	for (const path of [".agents", ".codex"])
		cpSync(path, join(dir, path), { recursive: true });
	const result = execFileSync(process.execPath, [resolve(".agents/scripts/workflow.mjs"), "status", task.change], {cwd: dir, encoding: "utf8"});
	assert.match(result, /status: blocked/);
	assert.match(result, /stage: verify/);
});

test("harness and product run the same linked artifact check", () => {
	const root = JSON.parse(read("package.json"));
	const product = JSON.parse(read("templates/product/package.json"));
	for (const pkg of [root, product]) {
		assert.equal(pkg.devDependencies["@fission-ai/openspec"], undefined);
		assert.equal(pkg.scripts["spec:validate"], undefined);
		assert.equal(pkg.scripts.artifacts, "node .agents/scripts/artifacts.mjs");
		assert.equal(pkg.scripts["artifacts:validate"], "node .agents/scripts/artifacts.mjs validate");
		assert.equal(pkg.scripts.check, "node .agents/scripts/preflight.mjs --run check:project");
		assert.equal(pkg.scripts["check:ci"], "node .agents/scripts/preflight.mjs --run check:ci:project");
		assert.ok(pkg.scripts["check:ci:project"].split(" && ").includes("pnpm check:project"));
		const runner = "node .agents/scripts/check-runner.mjs " + (pkg === root ? "harness" : "product");
		assert.equal(pkg.scripts["check:project"], runner + " check");
		assert.equal(pkg.scripts["check:ci:project"], "pnpm check:project && " + runner + " ci");
		assert.match(read(".agents/scripts/check-inventory.mjs"), /"artifacts:validate"/);
	}
});

test("Graphify is a required part of every product profile", () => {
	const config = parse(read("examples/minimal.yaml"));
	assert.equal(plan(config).graphify,"required");
	assert.throws(() => plan({ ...config, harness: { graphify: false } }), /harness.graphify/);
});

test("legacy profiles retire the old validator without rewriting the consumer file", t => {
	const path = join(scratch(t), "broccoli.yaml");
	const input = "product: pilot\nharness:\n  openspec: true\n  graphify: false\n";
	writeFileSync(path, input);
	const {config, result} = loadProfile(path);
	assert.deepEqual(config.harness, {});
	assert.equal(result.graphify, "required");
	assert.equal(read(path), input);
});
