import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join, resolve } from "node:path";
import test from "node:test";
import { preflight } from "../.agents/scripts/preflight.mjs";

const cli = resolve(".agents/scripts/preflight.mjs");

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-preflight-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const bin = join(cwd, "bin");
	const cargoHome = join(cwd, "cargo-home");
	const cargoBin = join(cargoHome, "bin");
	mkdirSync(bin);
	mkdirSync(cargoBin, { recursive: true });
	const env = { PATH: bin, CARGO_HOME: cargoHome };
	const stub = (directory, tool, script) =>
		writeFileSync(join(directory, tool), "#!/bin/sh\n" + script + "\n", { mode: 0o755 });
	return { cwd, env, bin, cargoBin, stub };
}

test("preflight adds the installed Cargo toolchain only to the child environment", (t) => {
	const { cwd, env, bin, cargoBin, stub } = fixture(t);
	stub(bin, "pnpm", 'echo "11.25.0"');
	stub(cargoBin, "cargo", 'echo "cargo 1.98.0"');
	stub(cargoBin, "rustc", 'echo "rustc 1.98.0"');
	const outcome = preflight({ cwd, env });
	assert.deepEqual(outcome.problems, []);
	assert.equal(outcome.env.PATH, [bin, cargoBin].join(delimiter));
	assert.equal(env.PATH, bin);
});

test("preflight reports missing and incompatible prerequisites with recovery hints", (t) => {
	const { cwd, env, bin, stub } = fixture(t);
	stub(bin, "pnpm", 'echo "11.24.0"');
	stub(bin, "cargo", 'echo "cargo 1.97.0"');
	const outcome = preflight({ cwd, env });
	assert.equal(outcome.problems.length, 3);
	assert.match(outcome.problems[0], /pnpm.*11\.24\.0.*11\.25\.0.*npm install/);
	assert.match(outcome.problems[1], /Cargo.*1\.97\.0.*1\.98\.0.*rustup/);
	assert.match(outcome.problems[2], /rustc.*missing.*rustup/);
});

test("the preflight CLI stops the requested check before it runs", (t) => {
	const { cwd, env, bin, cargoBin, stub } = fixture(t);
	stub(bin, "pnpm", 'if [ "$1" = "--version" ]; then echo "11.25.0"; else cargo --version && : > ran; fi');
	stub(cargoBin, "cargo", 'echo "cargo 1.98.0"');
	const args = [cli, "--run", "check:project"];
	const failed = spawnSync(process.execPath, args, { cwd, env, encoding: "utf8" });
	assert.equal(failed.status, 1);
	assert.match(failed.stderr, /rustc.*missing/);
	assert.equal(existsSync(join(cwd, "ran")), false);
	stub(cargoBin, "rustc", 'echo "rustc 1.98.0"');
	const passed = spawnSync(process.execPath, args, { cwd, env, encoding: "utf8" });
	assert.equal(passed.status, 0, passed.stderr);
	assert.match(passed.stdout, /cargo 1\.98\.0/);
	assert.equal(existsSync(join(cwd, "ran")), true);
});
