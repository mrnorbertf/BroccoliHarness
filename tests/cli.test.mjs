import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
	appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
	readlinkSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const source = fileURLToPath(new URL("..", import.meta.url));
const runner = ".agents/scripts/workflow.mjs";
const installManifest = ".broccoli/install.json";
const adoptionProfile = ".broccoli/adoption.json";

function run(cwd, program, args, { status = 0, env = process.env } = {}) {
	const result = spawnSync(program, args, { cwd, env, encoding: "utf8", timeout: 120_000 });
	assert.ifError(result.error);
	assert.equal(result.status, status, [
		program, ...args, result.stdout, result.stderr, result.signal,
	].join(" "));
	return result.stdout + result.stderr;
}

function put(root, file, contents) {
	const path = join(root, file);
	mkdirSync(dirname(path), { recursive: true });
	writeFileSync(path, contents);
}

function read(root, file) {
	return readFileSync(join(root, file), "utf8");
}

function captureFiles(root) {
	const entries = Object.create(null);
	function visit(relative = "") {
		for (const entry of readdirSync(join(root, relative), { withFileTypes: true })) {
			const path = join(relative, entry.name);
			if (entry.isDirectory()) visit(path);
			else if (entry.isSymbolicLink()) entries[path] = readlinkSync(join(root, path));
			else entries[path] = readFileSync(join(root, path));
		}
	}
	visit();
	return entries;
}

function fixture(root, files) {
	mkdirSync(root);
	for (const [name, body] of Object.entries(files)) put(root, name, body);
	return root;
}

function packedCLI(root, native) {
	const out = join(root, "release");
	const npmPrefix = join(root, "tool");
	if (native) {
		run(source, "cargo", ["build", "--locked", "--manifest-path", ".agents/cli/Cargo.toml", "--target-dir", "target/broccoli-cli"]);
		run(source, join(source, "target/broccoli-cli/debug/broccoli"), ["pack:cli", "--out", out]);
	} else run(source, process.execPath, ["scripts/pack-cli.mjs", "--out", out]);
	const packages = readdirSync(out).filter(file => file.endsWith(".tgz"));
	assert.equal(packages.length, 1, "Expected one installable package");
	mkdirSync(npmPrefix);
	run(root, "npm", ["install", "--offline", "--ignore-scripts", "--no-fund", "--no-audit",
		"--prefix", npmPrefix, join(out, packages[0])], {
		env: { ...process.env, npm_config_cache: join(root, "npm-cache") },
	});
	const cli = join(npmPrefix, "node_modules", ".bin", "broccoli");
	assert.ok(existsSync(cli), "The package exports a broccoli executable");
	return cli;
}

async function checkDashboard(cwd, cli) {
	const child = spawn(cli, ["dashboard", "--port", "0"], { cwd, stdio: ["ignore", "pipe", "pipe"] });
	const exit = once(child, "exit");
	let output = "";
	child.stderr.on("data", chunk => { output += chunk; });
	try {
		const listening = new Promise((resolve, reject) => {
			child.stdout.on("data", chunk => {
				output += chunk;
				const url = /http:\/\/127\.0\.0\.1:\d+(?=\s)/.exec(output)?.[0];
				if (url) resolve(url);
			});
			exit.then(() => reject(new Error("Dashboard exited before listening\n" + output)), reject);
		});
		const signal = AbortSignal.timeout(15_000);
		const url = await Promise.race([listening, once(signal, "abort").then(() => {
			throw new Error("Dashboard did not start\n" + output);
		})]);
		const page = await fetch(url, { signal });
		assert.equal(page.status, 200);
		assert.match(await page.text(), /dashboard\.js/);
		for (const path of ["/dashboard.js", "/dashboard.css", "/api/tasks"]) {
			const response = await fetch(url + path, { signal });
			assert.equal(response.status, 200, path);
			assert.ok((await response.text()).length > 0, path);
		}
	} finally {
		child.kill();
		await exit;
	}
}

for (const native of [false, true]) test(native
	? "[rust-cli] Install and upgrade from the distributed CLI"
	: "[one-command] Manage an existing project", async t => {
	const root = mkdtempSync(join(tmpdir(), "broccoli-packed-cli-"));
	t.after(() => rmSync(root, { force: true, recursive: true }));
	const binary = packedCLI(root, native);
	const cli = (cwd, args, status) => run(cwd, binary, args, { status });
	const guidance = "# Project guidance\n\nUse local code conventions.\n";
	const agentSelection = ["--agents", "codex,claude,cursor", "--profile", "recommended"];

	await t.test("adopt a Python repository and keep project-owned guidance through uninstall", () => {
		const python = fixture(join(root, "python-app"), {
			"AGENTS.md": guidance,
			".agents/project-guidance.md": "Keep this repository-specific guidance.\n",
			".gitignore": "__pycache__/\n",
			"pyproject.toml": '[project]\nname = "python-app"\nversion = "0.1.0"\n',
			"tests/__init__.py": "",
			"tests/test_app.py": "import unittest\n\nclass AppTest(unittest.TestCase):\n    def test_ready(self):\n        self.assertTrue(True)\n",
		});
		const guidancePath = join(python, "AGENTS.md");
		chmodSync(guidancePath, 0o600);
		run(python, "git", ["init", "--quiet"]);
		run(python, "git", ["add", "--", "AGENTS.md", "pyproject.toml"]);
		const before = captureFiles(python);
		cli(python, ["init", "--yes", "--dry-run", ...agentSelection]);
		assert.deepEqual(captureFiles(python), before);
		cli(python, ["init", "--yes", ...agentSelection]);
		const profile = JSON.parse(read(python, adoptionProfile));
		assert.equal(profile.manager, "python");
		assert.ok(profile.checks.length > 0);
		assert.ok(existsSync(join(python, installManifest)));
		assert.ok(read(python, "AGENTS.md").includes(guidance.trim()));
		assert.equal(statSync(guidancePath).mode & 0o777, 0o600);
		assert.match(read(python, "CLAUDE.md"), /Broccoli workflow/);
		assert.match(read(python, ".cursor/rules/broccoli.mdc"), /^---\n[\s\S]*?alwaysApply: true\n[\s\S]*?Broccoli workflow/);
		for (const skill of ["broccoli-accesslint", "broccoli-visualize"])
			assert.ok(existsSync(join(python, ".agents", "skills", skill, "SKILL.md")), skill);
		assert.ok(!existsSync(join(python, "package.json")), "Adoption keeps Python project metadata in pyproject.toml");
		assert.ok(!existsSync(join(python, "Cargo.toml")), "Adoption uses the Python project stack");
		assert.deepEqual(readFileSync(join(python, ".git", "index")), before[".git/index"]);
		run(python, process.execPath, [runner, "check"]);
		cli(python, ["doctor"]);
		const checkpoint = JSON.stringify({
			version: 1, change: "kept", route: "research", mode: "solo", stage: "deliver",
			status: "done", revision: "saved", history: [{ action: "start" }, { action: "pass", stage: "deliver" }],
		});
		put(python, ".work/kept.yaml", checkpoint);
		const installed = captureFiles(python);
		cli(python, ["init", "--yes", ...agentSelection]);
		cli(python, ["update", "--dry-run"]);
		assert.deepEqual(captureFiles(python), installed);
		cli(python, ["update"]);
		assert.deepEqual(captureFiles(python), installed);
		put(python, runner, "// Local changes to a managed file\n");
		const edited = captureFiles(python);
		assert.match(cli(python, ["update"], 1), /conflict|modified|changed/i);
		assert.deepEqual(captureFiles(python), edited);
		assert.match(cli(python, ["uninstall", "--yes"], 1), /conflict|modified|changed/i);
		assert.deepEqual(captureFiles(python), edited);
		put(python, runner, installed[runner]);
		cli(python, ["uninstall", "--yes"]);
		assert.equal(read(python, ".work/kept.yaml"), checkpoint);
		rmSync(join(python, ".work/kept.yaml"));
		assert.deepEqual(captureFiles(python), before);
		assert.equal(statSync(guidancePath).mode & 0o777, 0o600);
	});

	await t.test("reuse the npm package and preserve its lockfile and scripts", async () => {
		const pkg = { name: "npm-app", version: "1.0.0", scripts: { test: "node --test test.mjs" } };
		const lock = { name: pkg.name, version: pkg.version, lockfileVersion: 3, requires: true,
			packages: { "": { name: pkg.name, version: pkg.version } } };
		const app = fixture(join(root, "node-app"), {
			"package.json": JSON.stringify(pkg, null, 2) + "\n",
			"package-lock.json": JSON.stringify(lock, null, 2) + "\n",
			"test.mjs": 'import assert from "node:assert/strict"\nassert.equal(2 + 2, 4)\n',
		});
		const before = captureFiles(app);
		cli(app, ["init", "--yes", "--agents", "codex", "--profile", "minimal"]);
		const profile = JSON.parse(read(app, adoptionProfile));
		assert.equal(profile.manager, "npm");
		assert.ok(profile.checks.some(command => command.join(" ") === "npm run test"));
		run(app, process.execPath, [runner, "check"]);
		cli(app, ["doctor"]);
		await checkDashboard(app, binary);
		cli(app, ["uninstall", "--yes"]);
		assert.deepEqual(captureFiles(app), before);
	});

	await t.test("a linked destination blocks init without writing any files", () => {
		const shared = fixture(join(root, "shared"), { "owned.txt": "Project owner file\n" });
		const app = fixture(join(root, "linked-app"), {
			"package.json": '{"name":"linked-app","scripts":{"test":"node --test"}}\n',
			"AGENTS.md": guidance,
		});
		symlinkSync(shared, join(app, ".agents"), "dir");
		const before = captureFiles(app);
		const sharedBefore = captureFiles(shared);
		assert.match(cli(app, ["init", "--yes"], 1), /unsafe|directory|link/i);
		assert.deepEqual(captureFiles(app), before);
		assert.deepEqual(captureFiles(shared), sharedBefore);
	});

	await t.test("uninstall preserves a rule added after the managed ignore block", () => {
		const app = fixture(join(root, "bare-ignore"), { ".gitignore": "secrets.env" });
		cli(app, ["init", "--yes"]);
		appendFileSync(join(app, ".gitignore"), "private/\n");
		cli(app, ["uninstall", "--yes"]);
		assert.equal(read(app, ".gitignore"), "secrets.env\nprivate/\n");
	});

	await t.test("invalid project configuration rolls back installation", () => {
		const app = fixture(join(root, "invalid-config"), {
			".broccoli/config.yaml": "version: [\n",
			"AGENTS.md": guidance,
		});
		const before = captureFiles(app);
		cli(app, ["init", "--yes"], 1);
		assert.deepEqual(captureFiles(app), before);
		assert.ok(!existsSync(join(app, ".broccoli-upgrade")));
	});

	await t.test("Claude-only adoption preserves an existing project roadmap", () => {
		const roadmap = "# Library plans\n\n- Review parsing behavior.\n";
		const claude = "# Project guidance\n\nReview the test fixtures before changing the parser.\n";
		const app = fixture(join(root, "claude-app"), {
			"AGENTS.md": guidance,
			"CLAUDE.md": claude,
			"ROADMAP.md": roadmap,
			"package.json": '{"name":"claude-app","scripts":{"test":"node --test"}}\n',
		});
		const before = captureFiles(app);
		cli(app, ["init", "--yes", "--agents", "claude", "--profile", "minimal"]);
		assert.equal(read(app, "ROADMAP.md"), roadmap);
		assert.equal(read(app, "AGENTS.md"), guidance);
		assert.ok(read(app, "CLAUDE.md").includes(claude.trim()));
		assert.match(read(app, "CLAUDE.md"), /\.broccoli\/ROADMAP\.md/);
		assert.match(read(app, ".broccoli/ROADMAP.md"), /## Now/);
		assert.ok(!existsSync(join(app, ".codex", "agents")));
		run(app, process.execPath, [runner, "check"]);
		cli(app, ["doctor"]);
		cli(app, ["uninstall", "--yes"]);
		assert.deepEqual(captureFiles(app), before);
	});

	await t.test("create the full starter from the standalone executable", () => {
		const app = join(root, "demo");
		cli(root, ["create", "demo", "--no-install"]);
		assert.ok(read(app, ".gitignore").includes("node_modules/"));
		for (const file of ["Cargo.lock", "pnpm-lock.yaml", "DESIGN.md", "apps/web/src/main.tsx",
			"apps/backend/src/main.rs", ".agents/managed.json", runner]) {
			assert.ok(existsSync(join(app, file)), file);
		}
		const before = captureFiles(app);
		assert.match(cli(root, ["create", "demo", "--no-install"], 1), /already exists/i);
		assert.deepEqual(captureFiles(app), before);
	});

	await t.test("run the setup script from the new starter directory by default", () => {
		const bin = join(root, "fake-bin");
		const log = join(root, "setup-call.json");
		put(bin, "pnpm", `#!/usr/bin/env node
const { writeFileSync } = require("node:fs");
writeFileSync(process.env.BROCCOLI_TEST_SETUP_LOG, JSON.stringify({
	args: process.argv.slice(2), cwd: process.cwd(),
}));
process.exitCode = Number(process.env.BROCCOLI_TEST_SETUP_EXIT);
`);
		chmodSync(join(bin, "pnpm"), 0o755);
		const env = { ...process.env, PATH: bin + delimiter + process.env.PATH,
			BROCCOLI_TEST_SETUP_LOG: log, BROCCOLI_TEST_SETUP_EXIT: "0" };
		assert.match(run(root, binary, ["create", "default-demo"], { env }), /Setup complete/);
		assert.deepEqual(JSON.parse(readFileSync(log, "utf8")), {
			args: ["run", "setup"],
			cwd: realpathSync(join(root, "default-demo")),
		});

		const failure = run(root, binary, ["create", "setup-error"], {
			env: { ...env, BROCCOLI_TEST_SETUP_EXIT: "2" },
			status: 1,
		});
		assert.match(failure, /Project retained at .*setup-error[\s\S]*pnpm run setup/);
		assert.ok(existsSync(join(root, "setup-error", "pnpm-lock.yaml")));
	});
});
