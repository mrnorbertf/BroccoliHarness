import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { loadCriteria, observations } from "../scripts/mode-evidence.mjs";
import { report } from "../scripts/mode-evals.mjs";

test("[qa-evidence-recovery] Live mode evaluation uses trusted checks and preserves existing fingerprints", async t => {
	const directory = mkdtempSync(join(tmpdir(), "mode-evidence-test-"));
	t.after(() => rmSync(directory, { recursive: true, force: true }));
	const root = join(directory, "candidate");
	mkdirSync(root);
	const git = (...args) => execFileSync("git", args, { cwd: root, stdio: "pipe" });
	git("init", "-q");
	writeFileSync(join(root, "candidate.txt"), "candidate");
	git("add", "candidate.txt");
	git("-c", "user.name=Test", "-c", "user.email=test@example.test", "-c",
		"commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-qm", "candidate");

	const trial = { task: "example", grader: "a".repeat(64), input: "existing input",
		prompt: "existing prompt", mode: "solo", model: "model", effort: "low", status: "done" };
	const historical = structuredClone(trial);
	const fact = { criterion: "Checked", check: "Trusted check", observation: "Observed fact", source: "check.mjs" };
	const gap = { criterion: "Uncovered", check: "No result", observation: null, source: "check.mjs" };
	const mapping = { grader: trial.grader, tasks: { example: { passed: 1, rows: [fact, gap] } } };
	const path = join(directory, "criteria.json");
	writeFileSync(path, JSON.stringify(mapping));
	const criteria = loadCriteria(path, trial);
	assert.throws(() => loadCriteria(path, { ...trial, grader: "b".repeat(64) }), /Invalid trusted/);
	assert.throws(() => loadCriteria(path, { ...trial, task: "other" }), /Invalid trusted/);
	writeFileSync(path, JSON.stringify({ ...mapping, tasks: { example: { passed: 1, rows: [fact, fact] } } }));
	assert.throws(() => loadCriteria(path, trial), /Invalid trusted/);
	writeFileSync(path, JSON.stringify({ ...mapping, tasks: {
		example: { passed: 1, rows: [{ ...fact, observation: "x".repeat(1001) }] },
	} }));
	assert.throws(() => loadCriteria(path, trial), /Invalid trusted/);

	const check = { status: 0, ok: true, passed: 1, failed: 0, summary: "Agent says Uncovered passed" };
	const options = { task: trial.task, root };
	assert.deepEqual(await observations(criteria, check, options), [fact, gap]);
	for (const failed of [{ status: 1 }, { ok: false }, { passed: 2 }, { failed: 1 }]) {
		await assert.rejects(observations(criteria, { ...check, ...failed }, options), /Invalid trusted/);
	}
	await assert.rejects(observations(criteria, check, { ...options, task: "other" }), /Invalid trusted/);

	const supplemental = { ...gap, check: "Independent supplemental check", observation: "Observed", source: "probe.mjs" };
	async function runProbe(name, body, inside = false) {
		const probe = join(inside ? root : directory, name + ".mjs");
		writeFileSync(probe, `export async function probe(task, root) { ${body} }`);
		return observations(criteria, check, { ...options, probe });
	}
	assert.deepEqual(await runProbe("gap", `return ${JSON.stringify([supplemental])};`),
		[fact, { ...supplemental, source: "Supplemental probe · probe.mjs" }]);
	assert.deepEqual(await runProbe("worker-failed", "throw Error('worker failed');"), [fact, gap]);
	assert.deepEqual(await runProbe("unresolved", `return ${JSON.stringify([gap])};`), [fact, gap]);
	await assert.rejects(runProbe("overwrite", `return ${JSON.stringify([fact])};`), /Invalid trusted/);
	await assert.rejects(runProbe("unknown", `return ${JSON.stringify([{ ...gap, criterion: "Unknown" }])};`),
		/Invalid trusted/);
	await assert.rejects(runProbe("candidate-owned", "return [];", true), /Invalid trusted/);
	await assert.rejects(runProbe("mutating", `
		const { writeFileSync } = await import("node:fs");
		writeFileSync(root + "/candidate.txt", "changed");
		return [];
	`), /Invalid trusted/);

	assert.deepEqual(trial, historical);
	const rows = ["solo", "auto", "team"].map(mode => ({ ...historical, mode }));
	assert.ok(report(rows).attempts.every(attempt => attempt.comparable && attempt.grader === historical.grader &&
		attempt.input === historical.input && attempt.prompt === historical.prompt));
});
