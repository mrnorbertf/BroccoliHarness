import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const feedback = fileURLToPath(new URL("../.agents/scripts/feedback.mjs", import.meta.url));
const exportFile = (cwd) => join(cwd, ".work/feedback-export.json");
const slotFile = (cwd, slot) => join(cwd, ".work/feedback-imports", slot + ".json");
const localLog = (cwd) => join(cwd, ".work/feedback.jsonl");
const read = (path) => readFileSync(path, "utf8");

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-transfer-test-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	mkdirSync(join(cwd, ".work"));
	return cwd;
}

function run(cwd, args, status = 0) {
	const result = spawnSync(process.execPath, [feedback, ...args], { cwd, encoding: "utf8" });
	assert.equal(result.status, status, result.stderr + result.stdout);
	return result.stdout + result.stderr;
}

function snapshot(events = 1) {
	return { version: 1, tasks: 1, groups: [{ signal: "workflow.block", stage: "discovery", events, tasks: 1 }] };
}

function localEvent() {
	return JSON.stringify({ at: "2026-12-20T01:02:03.000Z", task: "receiver-local",
		source: "workflow", category: "success", pattern: "verify.passed", stage: "verify", step: 1 }) + "\n";
}

test("feedback export contains only fixed aggregate labels and distinct task counts", (t) => {
	const cwd = fixture(t);
	const common = { at: "2026-12-20T01:02:03.000Z", source: "workflow", category: "friction",
		task: "private-task", pattern: "workflow.block", stage: "discovery", step: 1,
		version: "1.0.0-private", project: "/home/private/project", revision: "private-commit" };
	const custom = { ...common, stage: "privatestage", source: "explicit", category: "correction",
		observation: "Private note from a traceback", pattern: "private.pattern", task: "another-task" };
	const local = [common, common, { ...common, step: 2 }, { ...common, stage: "privatestage" },
		custom, { ...common, source: "synthetic", task: "synthetic-task" }];
	writeFileSync(localLog(cwd), local.map((entry) => JSON.stringify(entry)).join("\n") + "\n");
	run(cwd, ["export"]);
	const raw = read(exportFile(cwd));
	assert.doesNotMatch(raw, /private|another-task|synthetic-task|2026-12-20/i);
	const result = JSON.parse(raw);
	assert.deepEqual(Object.keys(result).sort(), ["groups", "tasks", "version"]);
	assert.equal(result.version, 1);
	assert.equal(result.tasks, 2);
	assert.deepEqual(
		result.groups.sort((a, b) => a.signal.localeCompare(b.signal) || a.stage.localeCompare(b.stage)),
		[
			{ signal: "note.correction", stage: "all", events: 1, tasks: 1 },
			{ signal: "workflow.block", stage: "discovery", events: 2, tasks: 1 },
			{ signal: "workflow.block", stage: "other", events: 1, tasks: 1 },
		],
	);
	run(cwd, ["export"]);
	assert.equal(read(exportFile(cwd)), raw);
});

test("feedback import replaces one slot, keeps identical sources separate and never re-exports them", (t) => {
	const sender = fixture(t);
	const receiver = fixture(t);
	const source = join(sender, "transfer.json");
	const put = (slot) => run(receiver, ["import", source, "--slot", String(slot)]);
	const local = localEvent();
	writeFileSync(localLog(receiver), local);
	run(receiver, ["export"]);
	const beforeImports = read(exportFile(receiver));
	writeFileSync(source, JSON.stringify(snapshot()));
	put(1);
	const firstReport = run(receiver, ["report"]);
	assert.match(firstReport, /workflow\.block/);
	put(1);
	assert.equal(run(receiver, ["report"]), firstReport);
	put(2);
	const review = run(receiver, ["review"]);
	assert.match(review, /workflow\.block/);
	assert.match(review, /2 (?:slots|projects|sources)/i);
	assert.equal(read(slotFile(receiver, 1)), read(slotFile(receiver, 2)));
	writeFileSync(source, JSON.stringify(snapshot(3)));
	put(1);
	assert.deepEqual(JSON.parse(read(slotFile(receiver, 1))), snapshot(3));
	assert.deepEqual(JSON.parse(read(slotFile(receiver, 2))), snapshot());
	const group = run(receiver, ["report"]).split("\n").find((line) => line.includes("workflow.block"));
	assert.match(group, /4 (?:events|occurrences)/i);
	assert.equal(read(localLog(receiver)), local);
	run(receiver, ["export"]);
	assert.equal(read(exportFile(receiver)), beforeImports);
});

test("feedback import rejects invalid snapshots without printing contents or replacing accepted data", (t) => {
	const cwd = fixture(t);
	const source = join(cwd, "received.json");
	const args = ["import", source, "--slot", "1"];
	const accepted = snapshot();
	const group = accepted.groups[0];
	writeFileSync(source, JSON.stringify(accepted));
	run(cwd, args);
	const before = read(slotFile(cwd, 1));
	for (const payload of [
		'{"private-field":',
		JSON.stringify(accepted) + " ".repeat(65 * 1024),
		JSON.stringify({ ...accepted, privateField: "private-value" }),
		JSON.stringify({ ...accepted, version: 2 }),
		JSON.stringify({ ...accepted, groups: [{ ...group, signal: "private-value" }] }),
		JSON.stringify({ ...accepted, groups: [{ ...group, stage: "private-value" }] }),
		JSON.stringify({ ...accepted, groups: [{ ...group, text: "private-value" }] }),
		JSON.stringify({ ...accepted, groups: [group, group] }),
		JSON.stringify({ ...accepted, groups: [{ ...group, tasks: 2 }] }),
		JSON.stringify({ ...accepted, tasks: 0 }),
		JSON.stringify({ ...accepted, tasks: 2 }),
		JSON.stringify({ ...accepted, groups: [{ ...group, events: 1.5 }] }),
	]) {
		writeFileSync(source, payload);
		assert.doesNotMatch(run(cwd, args, 1), /private-(?:field|value)/i);
		assert.equal(read(slotFile(cwd, 1)), before);
	}
	writeFileSync(source, JSON.stringify(accepted));
	for (const slot of ["0", "10000", "../private-value"]) {
		assert.doesNotMatch(run(cwd, ["import", source, "--slot", slot], 1), /private-value/);
	}
});

test("feedback report and review skip a corrupt imported slot and retain valid counts", (t) => {
	const cwd = fixture(t);
	const source = join(cwd, "received.json");
	writeFileSync(source, JSON.stringify(snapshot(3)));
	run(cwd, ["import", source, "--slot", "1"]);
	writeFileSync(slotFile(cwd, 2), '{"private-value":');
	for (const command of ["report", "review"]) {
		const output = run(cwd, [command]);
		assert.match(output, /(?:skipped|invalid).*slot.*2/i);
		assert.doesNotMatch(output, /private-value/);
		const group = output.split("\n").find((line) => line.includes("workflow.block"));
		assert.match(group, /3 (?:events|occurrences)/i);
	}
});

test("feedback transfer refuses links at the local storage boundary", (t) => {
	const cwd = fixture(t);
	const outside = fixture(t);
	const source = join(outside, "received.json");
	const original = JSON.stringify(snapshot());
	writeFileSync(source, original);
	writeFileSync(localLog(cwd), localEvent());
	symlinkSync(source, exportFile(cwd));
	run(cwd, ["export"], 1);
	assert.equal(read(source), original);
	symlinkSync(outside, join(cwd, ".work/feedback-imports"));
	run(cwd, ["import", source, "--slot", "1"], 1);
	assert.equal(existsSync(join(outside, "1.json")), false);
});
