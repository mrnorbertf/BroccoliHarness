import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync,
	readdirSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import test from "node:test";

const source = resolve(import.meta.dirname, "..");
const workflow = ".agents/scripts/workflow.mjs";
const visualize = ".agents/skills/broccoli-visualize/SKILL.md";
const tailwind = ".agents/skills/broccoli-tailwind-design-system/SKILL.md";
const owned = ".agents/skills/team-guidance/SKILL.md";
const routed = ".broccoli/skills/project-review/SKILL.md";
const install = ".broccoli/install.json";

function command(cwd, executable, args, status = 0, env = process.env) {
	const result = spawnSync(executable, args, { cwd, env, encoding: "utf8", timeout: 120_000 });
	assert.ifError(result.error);
	const output = result.stdout + result.stderr;
	assert.equal(result.status, status, [executable, ...args, output, result.signal].join(" "));
	return output;
}

function put(root, path, body) {
	const file = join(root, path);
	mkdirSync(dirname(file), { recursive: true });
	writeFileSync(file, body);
}

function files(root, dir = "") {
	const entries = [];
	for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
		const path = join(dir, entry.name);
		if (entry.isDirectory()) entries.push(...Object.entries(files(root, path)));
		else entries.push([path, readFileSync(join(root, path))]);
	}
	return Object.fromEntries(entries);
}

function pack(root) {
	const release = join(root, "release");
	const tool = join(root, "tool");
	command(source, process.execPath, ["scripts/pack-cli.mjs", "--out", release]);
	const tarballs = readdirSync(release).filter(file => file.endsWith(".tgz"));
	assert.equal(tarballs.length, 1);
	mkdirSync(tool);
	command(root, "npm", ["install", "--offline", "--ignore-scripts", "--no-fund", "--no-audit",
		"--prefix", tool, join(release, tarballs[0])], 0, {
		...process.env, npm_config_cache: join(root, "npm-cache"),
	});
	return join(tool, "node_modules", ".bin", "broccoli");
}

const localSkill = [
	"---",
	"name: project-review",
	"description: Verify the project interaction",
	"scopes: [ui]",
	"stages: [verify]",
	"---",
	"Check the project interaction on both viewports.",
	"",
].join("\n");

test("[modular-install] Select independent components", async t => {
	const root = mkdtempSync(join(tmpdir(), "broccoli-modular-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const binary = pack(root);

	const project = name => {
		const cwd = join(root, name);
		mkdirSync(cwd);
		return cwd;
	};
	const cli = (cwd, args, status) => command(cwd, binary, args, status);
	const workflowCommand = (cwd, ...args) => command(cwd, process.execPath, [workflow, ...args]);
	const has = (cwd, path) => existsSync(join(cwd, path));

	await t.test("the workflow adopts a different stack and routes project-owned skills", () => {
		const app = project("python-app");
		put(app, "pyproject.toml", '[project]\nname = "python-app"\nversion = "0.1.0"\n');
		put(app, "test_app.py", "import unittest\n\nclass ReadyTest(unittest.TestCase):\n    def test_ready(self):\n        self.assertEqual(2 + 2, 4)\n");
		put(app, routed, localSkill);
		cli(app, ["init", "--skills", "none", "--yes"]);
		assert.ok(has(app, workflow));
		for (const path of [".agents/skills", "apps/web", "Cargo.toml", "package.json"])
			assert.ok(!has(app, path), path);
		const profile = JSON.parse(readFileSync(join(app, ".broccoli/adoption.json")));
		assert.equal(profile.manager, "python");
		assert.ok(profile.checks.length > 0);
		for (const [executable, ...args] of profile.checks)
			assert.match(command(app, executable, args), /Ran 1 test/);
		workflowCommand(app, "check");
		const guidance = workflowCommand(app, "skills", "verify", "ui,ai");
		assert.ok(guidance.includes(routed));
		assert.match(guidance, /--ds JSON/);
		assert.doesNotMatch(guidance, /\.agents\/skills\/broccoli-/);
		const before = files(app);
		cli(app, ["update"]);
		assert.deepEqual(files(app), before);
	});

	await t.test("update changes only the owned skill selection and rejects edits atomically", () => {
		const app = project("selective-project");
		put(app, owned, "# Keep team instructions\n");
		const body = readFileSync(join(app, owned));
		cli(app, ["init", "--skills", "none", "--yes"]);
		cli(app, ["update", "--skills", "recommended"]);
		assert.ok(has(app, tailwind));
		assert.ok(has(app, visualize));
		const recommended = files(app);
		cli(app, ["update", "--skills", "visualize", "--dry-run"]);
		assert.deepEqual(files(app), recommended);
		cli(app, ["update", "--skills", "visualize"]);
		assert.ok(has(app, visualize));
		assert.ok(!has(app, tailwind));
		workflowCommand(app, "check");
		assert.ok(workflowCommand(app, "skills", "verify", "visualize").includes(visualize));
		const before = files(app);
		appendFileSync(join(app, visualize), "\nLocal edits\n");
		const edited = files(app);
		assert.match(cli(app, ["update", "--skills", "none"], 1), /conflict|modified|changed/i);
		assert.deepEqual(files(app), edited);
		put(app, visualize, before[visualize]);
		cli(app, ["update", "--skills", "none"]);
		assert.ok(!has(app, visualize));
		assert.deepEqual(readFileSync(join(app, owned)), body);
		workflowCommand(app, "check");
		assert.match(workflowCommand(app, "skills", "verify", "ui"), /--ds JSON/);
		cli(app, ["uninstall", "--yes"]);
		assert.deepEqual(files(app), { [owned]: body });
	});

	await t.test("legacy inventories keep their default skills and local verification settings", () => {
		const app = project("legacy-project");
		put(app, "package.json", '{"name":"legacy","scripts":{"test":"node --test"}}\n');
		cli(app, ["init", "--profile", "minimal", "--yes"]);
		const manifest = JSON.parse(readFileSync(join(app, install)));
		delete manifest.engine;
		delete manifest.skills;
		put(app, install, JSON.stringify(manifest, null, 2) + "\n");
		const checks = readFileSync(join(app, ".broccoli/adoption.json"));
		const roadmap = readFileSync(join(app, "ROADMAP.md"));
		cli(app, ["update"]);
		assert.ok(has(app, tailwind));
		assert.ok(has(app, visualize));
		assert.deepEqual(readFileSync(join(app, ".broccoli/adoption.json")), checks);
		assert.deepEqual(readFileSync(join(app, "ROADMAP.md")), roadmap);
	});

	await t.test("engine toggles keep skills and edited project guidance", () => {
		const app = project("toggle");
		cli(app, ["init", "--skills", "visualize", "--yes"]);
		const roadmap = readFileSync(join(app,"ROADMAP.md"), "utf8").replace("Broccoli roadmap", "Local changes");
		put(app, "ROADMAP.md", "# Local changes\n");
		cli(app, ["update", "--no-engine"]);
		assert.ok(!has(app, workflow) && has(app, visualize));
		assert.ok(!has(app, "AGENTS.md"));
		assert.match(cli(app, ["update", "--engine"], 1), /required sections/);
		assert.ok(!has(app, workflow) && has(app, visualize));
		assert.equal(readFileSync(join(app,"ROADMAP.md"),"utf8"), "# Local changes\n");
		put(app, "ROADMAP.md", roadmap);
		cli(app, ["update", "--engine"]);
		assert.ok(has(app, workflow) && has(app, visualize));
		cli(app, ["doctor"]);
		assert.equal(readFileSync(join(app,"ROADMAP.md"),"utf8"), roadmap);
	});

	await t.test("skills install and uninstall independently of the workflow", () => {
		const app = project("skills-project");
		put(app, "package.json", JSON.stringify({packageManager:"deno@2"}));
		put(app, "AGENTS.md", "# Existing agent instructions\n");
		put(app, owned, "# Keep team instructions\n");
		const before = files(app);
		cli(app, ["init", "--no-engine", "--skills", "visualize", "--yes"]);
		assert.ok(has(app, visualize));
		assert.ok(has(app, ".agents/licenses/Aaryan1524.md"));
		for (const path of [tailwind, workflow, ".codex", "ROADMAP.md", ".broccoli/adoption.json", "apps"])
			assert.ok(!has(app, path), path);
		assert.deepEqual(readFileSync(join(app, "AGENTS.md")), before["AGENTS.md"]);
		cli(app, ["doctor"]);
		cli(app, ["uninstall", "--yes"]);
		assert.deepEqual(files(app), before);
	});

	await t.test("creation writes only the selected starter, engine and skills", () => {
		cli(root, ["create", "reference-app", "--no-engine", "--skills", "none", "--no-install"]);
		const reference = join(root, "reference-app");
		for (const path of ["apps/web/src/main.tsx", "apps/backend/src/main.rs", "pnpm-lock.yaml", "Cargo.lock"])
			assert.ok(has(reference, path), path);
		for (const path of [".agents", ".codex", ".broccoli", "ROADMAP.md"])
			assert.ok(!has(reference, path), path);
		const { scripts } = JSON.parse(readFileSync(join(reference, "package.json")));
		for (const name of ["setup", "api", "dev", "check", "check:ci"]) assert.ok(scripts[name], name);
		assert.ok(Object.values(scripts).every(script => !script.includes(".agents/")));
		assert.ok(!Object.hasOwn(scripts, "workflow"));

		cli(root, ["create", "reference-with-skills", "--no-engine", "--skills", "visualize", "--no-install"]);
		const withSkills = join(root, "reference-with-skills");
		assert.ok(has(withSkills, "apps/web/src/main.tsx"));
		assert.ok(has(withSkills, visualize));
		assert.ok(!has(withSkills, workflow));
		assert.ok(!has(withSkills, tailwind));

		cli(root, ["create", "bare-engine", "--template", "none", "--skills", "none"]);
		const bare = join(root, "bare-engine");
		assert.ok(has(bare, workflow));
		for (const path of [".agents/skills", "apps", "package.json", "Cargo.toml"])
			assert.ok(!has(bare, path), path);
		workflowCommand(bare, "check");

		cli(root, ["create", "generated-app", "--skills", "none", "--no-install"]);
		const generated = join(root, "generated-app");
		const appSource = "apps/web/src/main.tsx";
		const before = readFileSync(join(generated, appSource));
		assert.ok(has(generated, workflow));
		assert.ok(!has(generated, ".agents/skills"));
		cli(generated, ["update"]);
		assert.ok(!has(generated, ".agents/skills"));
		cli(generated, ["update", "--skills", "visualize"]);
		assert.ok(has(generated, visualize));
		assert.ok(!has(generated, tailwind));
		assert.deepEqual(readFileSync(join(generated, appSource)), before);
	});

	await t.test("generated projects can disable previously recommended skills", () => {
		cli(root, ["create", "reference-with-engine", "--no-install"]);
		const app = join(root, "reference-with-engine");
		assert.ok(has(app, tailwind));
		cli(app, ["update", "--skills", "none"]);
		assert.ok(!has(app, ".agents/skills"));
		assert.ok(has(app, workflow));
		for (const path of ["README.md", "AGENTS.md", ".agents/CONTEXT.md"]) {
			const text = readFileSync(join(app, path), "utf8");
			for (const [, target] of text.matchAll(/\]\(([^)\s]*skills\/[^)\s]+\.md)\)/g))
				assert.ok(has(app, join(dirname(path), target)), path + " links to " + target);
		}
	});

	await t.test("generated updates preserve a preexisting skill identical to the bundled copy", () => {
		cli(root, ["create", "preexisting-skill", "--skills", "none", "--no-install"]);
		const app = join(root, "preexisting-skill");
		const original = readFileSync(join(source, visualize));
		put(app, visualize, original);

		cli(app, ["update", "--skills", "recommended"]);
		assert.ok(has(app, tailwind));
		assert.deepEqual(readFileSync(join(app, visualize)), original);

		cli(app, ["update", "--skills", "none"]);
		assert.ok(!has(app, tailwind));
		assert.deepEqual(readFileSync(join(app, visualize)), original);
	});

	await t.test("invalid, unknown and empty selections have no side effects", () => {
		const app = project("invalid-selection");
		put(app, "AGENTS.md", "# Local rules\n");
		const before = files(app);
		cli(app, ["init", "--skills", "does-not-exist", "--yes"], 1);
		cli(app, ["init", "--no-engine", "--skills", "none", "--yes"], 1);
		assert.deepEqual(files(app), before);
		assert.ok(!has(app, install));
		cli(root, ["create", "empty-selection", "--template", "none", "--no-engine", "--skills", "none"], 1);
		cli(root, ["create", "unknown-starter", "--template", "does-not-exist", "--no-install"], 1);
		for (const path of ["empty-selection", "unknown-starter"])
			assert.ok(!has(root, path), path);
	});
});
