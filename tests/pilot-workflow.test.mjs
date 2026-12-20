import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { parse } from "yaml";
import { trials } from "./pilot/inputs.mjs";
import { scale } from "./pilot/scale.mjs";

// Exercise the fixtures offline. Live Codex sessions are never part of CI.
test("[pilot-workflow] Paired inputs and independent acceptance controls", t => {
	const temp = mkdtempSync(join(tmpdir(), "pilot-test-"));
	t.after(() => rmSync(temp, { recursive: true, force: true }));
	const root = join(temp, "pairs");
	execFileSync(process.execPath, ["tests/pilot/prepare.mjs", root]);
	const control = join(temp, "control.mjs");
	writeFileSync(control, `
		export const add = (rows, item) => rows.some(r => r.owner === item.owner && r.url === item.url)
			? rows : [...rows, item];
		export const unread = (rows, owner) => rows.filter(r => r.owner === owner && r.read !== true).map(r => r.title);
		export function select(rows, ids) {
			const first = new Map();
			for (const r of rows) if (!first.has(r.id)) first.set(r.id, r);
			return ids.map(id => first.get(id)).filter(Boolean);
		}
	`);
	for (const [id, { title }] of Object.entries({ ...trials, ...scale })) {
		const grader = [Object.hasOwn(scale, id) ? "tests/pilot/grade-scale.mjs" : "tests/pilot/grade.mjs", id];
		if (Object.hasOwn(trials, id)) execFileSync(process.execPath, [...grader, control]);
		const original = spawnSync(process.execPath, [...grader, join(root, id + "-cold-plain", "library.mjs")]);
		assert.equal(original.status, 1);
		assert.match(original.stderr.toString(), /AssertionError/);
		for (const phase of ["cold", "resume"]) {
			const plain = join(root, id + "-" + phase + "-plain");
			const solo = join(root, id + "-" + phase + "-solo");
			const files = ["TASK.md", "library.mjs", "tests/smoke.test.mjs"];
			if (phase === "resume") files.push("tests/started.test.mjs");
			for (const file of files)
				assert.deepEqual(readFileSync(join(plain, file)), readFileSync(join(solo, file)));
			assert.ok(!existsSync(join(plain, "AGENTS.md")));
			const checkpoint = join(solo, ".work", id + ".yaml");
			if (phase === "cold") assert.ok(!existsSync(checkpoint));
			else {
				const env = { ...process.env };
				delete env.NODE_TEST_CONTEXT;
				const red = spawnSync(process.execPath, ["--test", "--test-reporter=spec", "tests/started.test.mjs"],
					{ cwd: plain, encoding: "utf8", env });
				assert.equal(red.status, 1);
				assert.ok(red.stdout.includes("✖ [" + id + "] " + title), red.stdout + red.stderr);
				const state = parse(readFileSync(checkpoint, "utf8"));
				assert.deepEqual([state.mode, state.stage, state.status], ["solo", "implement", "blocked"]);
				assert.deepEqual(state.scenarios, [title]);
			}
		}
	}
});
