import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { bundleEvidence, outputParity, restoreStore, storeKey, testEvidence } from "../scripts/verification-stores.mjs";

async function fixture(t) {
	const root = await mkdtemp(join(tmpdir(), "verification-stores-test-"));
	t.after(() => rm(root, { recursive: true, force: true }));
	const seed = join(root, "seed");
	await writeFile(seed, "locked input");
	return { root, seed, snapshot: { path: seed, key: storeKey(["tool 1"], "lock") } };
}

test("[dependency-build-stores] Compare cold and restored stores with output parity", async (t) => {
	const { root, snapshot } = await fixture(t);
	const cold = join(root, "cold");
	const restored = join(root, "restored");
	await cp(snapshot.path, join(cold, "bundle.js"));
	assert.equal(restoreStore(snapshot, snapshot.key, join(restored, "bundle.js")), true);
	const baseline = { status: "passed", tests: testEvidence("✔ health (2.4ms)"), bundle: bundleEvidence(cold) };
	const sample = { status: "passed", tests: testEvidence("✔ health (0.1ms)"), bundle: bundleEvidence(restored) };
	assert.deepEqual(testEvidence("test health ... ok\ntest ignored ... ignored"), ["health"]);
	assert.equal(outputParity(baseline, sample), true);
	assert.equal(outputParity(baseline, { status: "unavailable" }), false);
	assert.equal(outputParity(baseline, { ...sample, tests: ["other test"] }), false);
	await writeFile(join(restored, "bundle.js"), "changed");
	assert.equal(outputParity(baseline, { ...sample, bundle: bundleEvidence(restored) }), false);
});

test("[dependency-build-stores] Reject incompatible snapshots and isolate parallel workers", async (t) => {
	const { root, seed, snapshot } = await fixture(t);
	const missing = join(root, "missing");
	assert.equal(restoreStore(snapshot, storeKey(["tool 1"], "changed"), missing), false);
	assert.equal(restoreStore(snapshot, storeKey(["tool 2"], "lock"), missing), false);
	await assert.rejects(readFile(missing), { code: "ENOENT" });
	const destinations = [join(root, "one"), join(root, "two")];
	await Promise.all(destinations.map(async (destination, index) => {
		assert.equal(restoreStore(snapshot, snapshot.key, destination), true);
		await writeFile(destination, String(index));
	}));
	assert.deepEqual(await Promise.all(destinations.map((destination) => readFile(destination, "utf8"))), ["0", "1"]);
	assert.equal(await readFile(seed, "utf8"), "locked input");
});

test("The CLI reports both unavailable lanes when package tools are missing", async (t) => {
	const { root } = await fixture(t);
	const bin = join(root, "bin");
	const cargoHome = join(root, "cargo-home");
	await Promise.all([mkdir(bin), mkdir(cargoHome)]);
	for (const tool of ["git", "tar"]) {
		const executable = execFileSync("sh", ["-c", 'command -v "$1"', "sh", tool], { encoding: "utf8" }).trim();
		await symlink(executable, join(bin, tool));
	}

	const output = join(root, "report.json");
	const script = fileURLToPath(new URL("../scripts/verification-stores.mjs", import.meta.url));
	const result = spawnSync(process.execPath, [script, output], {
		env: { ...process.env, PATH: bin, CARGO_HOME: cargoHome },
		encoding: "utf8",
	});
	assert.ifError(result.error);
	assert.equal(result.status, 1, result.stderr);
	const report = JSON.parse(await readFile(output, "utf8"));
	assert.ok(report.revision);
	for (const name of ["pnpm", "cargo"]) {
		assert.equal(report[name].status, "unavailable");
		assert.match(report[name].error, new RegExp(`spawnSync ${name} ENOENT`));
		assert.deepEqual(report[name].pairs, []);
	}
});
