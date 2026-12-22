import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, tmpdir } from "node:os";
import { join } from "node:path";
import { project } from "../.agents/scripts/guidance.mjs";
import { knowledgeIndex, plan } from "../.agents/scripts/plan.mjs";

const git = (cwd, ...args) => execFileSync("git", args, {
	cwd, encoding: "utf8",
	env: { PATH: process.env.PATH, HOME: process.env.HOME, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" },
}).trim();
const registry = ".agents/skill-sources.yaml";

const active = new Set();

export function commitFixture(root) {
	assert.ok(active.has(root) && project(root).local(".git", true));
	git(root, "-c", "user.email=test@example.org", "-c", "user.name=Test", "-c", "core.hooksPath=/dev/null",
		"commit", "--allow-empty", "-qm", "fixture");
}

export function fixture(source = process.cwd()) {
	const root = mkdtempSync(join(tmpdir(), "knowledge-"));
	const cleanup = () => {
		active.delete(root);
		rmSync(root, { recursive: true, force: true });
	};
	try {
		for (const path of [registry, ".agents/workflows", ".agents/stages", ".codex/agents", ".agents/skills", "docs"]) {
			const input = project(source).local(path, path !== registry);
			assert.ok(input, "Unsafe fixture input " + path);
			cpSync(input, join(root, path), {
				recursive: true,
				filter: file => !lstatSync(file).isSymbolicLink(),
			});
		}
		git(root, "init", "-q");
		active.add(root);
		commitFixture(root);
		return { root, cleanup };
	} catch (error) {
		cleanup();
		throw error;
	}
}

export function benchmark(root, count = 7) {
	function target() {
		assert.ok(active.has(root) && lstatSync(root).isDirectory(), "Expected a disposable fixture");
		const file = project(root).local(registry);
		assert.ok(file, "Unsafe fixture registry");
		return file;
	}
	const file = target();
	const original = readFileSync(file, "utf8");
	const input = { root, goal: "Add API workflow planning", scope: "api", files: ["docs/adaptive-planning.md"] };
	const samples = [];
	try {
		for (let i = 0; i < count; i++) {
			const row = {};
			const expected = plan(input);
			function measure(name, run, reference = expected) {
				const start = performance.now();
				const actual = run();
				row[name] = +(performance.now() - start).toFixed(3);
				assert.deepEqual(actual, reference);
			}
			let index;
			if (i % 2) measure("discovery", () => plan(input));
			measure("cold", () => plan(input, index = knowledgeIndex(root)));
			const entry = index.entry;
			assert.ok(entry);
			measure("warm", () => plan(input, index));
			assert.equal(index.entry, entry);
			if (!(i % 2)) measure("discovery", () => plan(input));
			writeFileSync(target(), original.replace("scopes: [api]", "scopes: [ui]"));
			const edited = plan(input);
			assert.notDeepEqual(edited.skills, expected.skills);
			if (i % 2) measure("edited", () => plan(input), edited);
			measure("refresh", () => plan(input, index), edited);
			assert.ok(index.entry && index.entry !== entry);
			if (!(i % 2)) measure("edited", () => plan(input), edited);
			writeFileSync(target(), original);
			samples.push(row);
		}
	} finally {
		writeFileSync(target(), original);
	}
	const medians = Object.fromEntries(Object.keys(samples[0]).map(key => {
		const values = samples.map(row => row[key]).sort((a, b) => a - b);
		return [key, (values[Math.floor(count / 2)] + values[Math.floor((count - 1) / 2)]) / 2];
	}));
	return { revision: git(".", "rev-parse", "HEAD"), node: process.version, platform: process.platform,
		cpu: cpus()[0].model, workload: "API workflow planning with guide hint", parity: true, unit: "ms", samples, medians };
}

if (import.meta.main) {
	const { root, cleanup } = fixture();
	try {
		console.log(JSON.stringify(benchmark(root), null, 2));
	} finally {
		cleanup();
	}
}
