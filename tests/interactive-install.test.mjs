import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

const source = resolve(import.meta.dirname, "..");
const driver = join(import.meta.dirname, "interactive-terminal.py");
const skill = ".agents/skills/broccoli-visualize/SKILL.md";
const workflow = ".agents/scripts/workflow.mjs";

function command(cwd, program, args, options = {}) {
	const result = spawnSync(program, args, { cwd, encoding: "utf8", timeout: 120_000, ...options });
	assert.ifError(result.error);
	const output = result.stdout + result.stderr;
	assert.equal(result.status, 0, [program, ...args, result.signal, output].join("\n"));
	return output;
}

function pack(root) {
	const out = join(root, "release");
	const prefix = join(root, "tool");
	command(source, process.execPath, ["scripts/pack-cli.mjs", "--out", out]);
	const archives = readdirSync(out).filter(name => name.endsWith(".tgz"));
	assert.equal(archives.length, 1);
	command(root, "npm", ["install", "--offline", "--ignore-scripts", "--no-fund", "--no-audit",
		"--prefix", prefix, join(out, archives[0])], {
		env: { ...process.env, npm_config_cache: join(root, "npm-cache") },
	});
	return join(prefix, "node_modules", ".bin", "broccoli");
}

function terminal(cwd, columns, binary, steps, args = []) {
	return command(cwd, "python3", [driver, String(columns), binary, ...args], {
		input: JSON.stringify(steps),
		env: { ...process.env, TERM: "xterm" },
		timeout: 40_000,
	});
}

test("[interactive-install] Choose installation components interactively", t => {
	const root = mkdtempSync(join(tmpdir(), "broccoli-interactive-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const binary = pack(root);
	const version = JSON.parse(readFileSync(join(source, "package.json"), "utf8")).version;
	assert.equal(command(root, binary, ["--version"]).trim(), version);
	assert.match(command(root, binary, []), /broccoli init/);

	const project = join(root, "project");
	mkdirSync(project);
	writeFileSync(join(project, "README.md"), "# My project\n");
	const chooseVisualize = [
		["Where would you like to install Broccoli?", "\r"],
		["Choose components", "\r"],
		["Choose skills", "\u001b[B\r"],
		["Select skills", "visualize"],
		["Filter > visualize", " \r"],
		["Choose coding agents", "\r"],
	];
	const cancelled = terminal(project, 52, binary, [
		...chooseVisualize,
		["Apply these selections?", "\u0003"],
	]);
	assert.match(cancelled, /cancel/i);
	assert.deepEqual(readdirSync(project), ["README.md"]);
	assert.equal(readFileSync(join(project, "README.md"), "utf8"), "# My project\n");

	terminal(project, 96, binary, [
		...chooseVisualize,
		["Apply these selections?", "\r"],
	]);
	assert.ok(existsSync(join(project, workflow)));
	assert.ok(existsSync(join(project, skill)));
	assert.deepEqual(readdirSync(join(project, ".agents/skills")), ["broccoli-visualize"]);
	assert.ok(!existsSync(join(project, "apps")));
	assert.equal(readFileSync(join(project, "README.md"), "utf8"), "# My project\n");
	const routed = command(project, process.execPath, [workflow, "skills", "verify", "visualize"]);
	assert.ok(routed.includes(skill), routed);
	terminal(project, 80, binary, [
		["Where would you like to install Broccoli?", "\u001b[B\r"],
		["Name the new project", "\r"],
		["Enter a name such as garden-app.", "starter-only\r"],
		["Choose components", "\u001b[B \u001b[B \r"],
		["Set up the new project?", "\u001b[B\r"],
		["Apply these selections?", "\r"],
	]);
	const starter = join(project, "starter-only");
	assert.ok(existsSync(join(starter, "apps/web/src/main.tsx")));
	assert.ok(existsSync(join(starter, "apps/backend/src/main.rs")));
	assert.ok(!existsSync(join(starter, ".agents")));
	assert.ok(!existsSync(join(starter, "node_modules")));
	terminal(project, 96, binary, [
		["Where would you like to install Broccoli?", "\r"],
		["Choose components", "\u001b[B \r"],
		["Apply these selections?", "\r"],
	]);
	assert.ok(existsSync(join(project, workflow)));
	assert.ok(!existsSync(join(project, ".agents/skills")));
	assert.equal(readFileSync(join(project, "README.md"), "utf8"), "# My project\n");
});
