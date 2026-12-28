import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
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

test("the preflight CLI stops the requested check before it runs", (t) => {
	const { cwd, env, bin, cargoBin, stub } = fixture(t);
	stub(bin, "node", 'echo "v24.18.0"');
	stub(bin, "pnpm", 'if [ "$1" = "--version" ]; then echo "11.25.0"; else cargo --version && : > ran; fi');
	stub(cargoBin, "cargo", 'echo "cargo 1.98.0"');
	const args = ["preflight", "--run", "check:project"];
	const failed = spawnSync(native, args, { cwd, env, encoding: "utf8" });
	assert.equal(failed.status, 1);
	assert.match(failed.stderr, /rustc.*missing/);
	assert.equal(existsSync(join(cwd, "ran")), false);
	stub(cargoBin, "rustc", 'echo "rustc 1.98.0"');
	const passed = spawnSync(native, args, { cwd, env, encoding: "utf8" });
	assert.equal(passed.status, 0, passed.stderr);
	assert.match(passed.stdout, /cargo 1\.98\.0/);
	assert.equal(existsSync(join(cwd, "ran")), true);
});
