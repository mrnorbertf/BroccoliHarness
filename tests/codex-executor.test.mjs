import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { execute } from "../.agents/scripts/codex-executor.mjs";

function fake(t) {
	const cwd = mkdtempSync(join(tmpdir(), "fake-executor-"));
	const path = process.env.PATH;
	process.env.PATH = cwd + ":" + path;
	process.env.BROCCOLI_TEST_SECRET = "not-for-worker";
	t.after(() => {
		process.env.PATH = path;
		delete process.env.BROCCOLI_TEST_SECRET;
		rmSync(cwd, { force: true, recursive: true });
	});
	writeFileSync(join(cwd, "codex"), `#!${process.execPath}
const fs = require("node:fs");
const args = process.argv.slice(2);
const packet = JSON.parse(fs.readFileSync(0, "utf8"));
const contract = args[args.indexOf("--output-schema") + 1];
fs.writeFileSync("observed", JSON.stringify({
	args, packet, contract, schema: JSON.parse(fs.readFileSync(contract)),
	secret: process.env.BROCCOLI_TEST_SECRET, worker: process.env.BROCCOLI_STAGE_WORKER
}));
if (packet.timeout) setInterval(() => {}, 1000);
console.error("private diagnostic");
fs.writeFileSync(args[args.indexOf("-o") + 1], JSON.stringify(packet.result));
console.log(JSON.stringify({type:"item.completed", text:"private diagnostic"}));
if (packet.failed) process.exit(1);
if (packet.invalid) console.log("private diagnostic");
if (!packet.incomplete) process.stdout.write(JSON.stringify({
	type:"turn.completed", usage:{ input_tokens:15, cached_input_tokens:packet.cached ?? 3, output_tokens:4 }
}));
`, { mode: 0o700 });
	return cwd;
}

const result = { status: "ready", artifacts: ["docs/plan.md"], summary: "Plan", evidence: ["Checked design"] };
test("stage uses stdin, fresh sessions, explicit authority, validated result and usage", async t => {
	const cwd = fake(t);
	for (const write of [false, true]) {
		const packet = { result, task: "internal prompt" };
		const { usage, ...reply } = await execute({ cwd, packet, write, model: "test-model", effort: "medium" });
		assert.deepEqual(reply, result);
		assert.deepEqual(usage, { model: "test-model", inputTokens: 15, cachedInputTokens: 3, outputTokens: 4, elapsedMs: usage.elapsedMs });
		const seen = JSON.parse(readFileSync(join(cwd, "observed")));
		assert.equal(seen.secret, undefined);
		assert.equal(seen.worker, "1");
		assert.deepEqual(seen.packet, packet);
		assert.deepEqual(seen.args.slice(0, 5), ["exec", "--ephemeral", "--json", "--sandbox", write ? "workspace-write" : "read-only"]);
		assert.equal(seen.args.at(-1), "-");
		assert.ok(!seen.args.join(" ").includes(packet.task));
		assert.deepEqual(seen.schema.required.sort(), Object.keys(result).sort());
		assert.ok(!existsSync(seen.contract));
	}
});

test("reject failed, malformed, incomplete or unsafe results without exposing worker logs", async t => {
	const cwd = fake(t);
	for (const option of [{ failed: true }, { invalid: true }, { incomplete: true }, { cached: 30 },
		{ result: { ...result, artifacts: ["../private"] } }, { result: { ...result, usage: {} } },
		{ result: { ...result, status: "ok" } }]) {
		await assert.rejects(execute({ cwd, packet: { result, ...option } }), e => {
			assert.doesNotMatch(e.message, /private/);
			return true;
		});
	}
	await assert.rejects(execute({ cwd, packet: { result, timeout: true }, timeoutMs: 200 }), /timed out/);
	await assert.rejects(execute({ cwd, packet: { result }, write: "true" }), /Invalid/);
});
