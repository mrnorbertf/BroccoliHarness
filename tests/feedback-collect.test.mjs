import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync,
	rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("../scripts/feedback.mjs", import.meta.url));
const snapshotFile = (root, slot) => join(root, ".work/feedback-imports", slot + ".json");
const journal = (root) => join(root, ".work/feedback.jsonl");
const read = (file) => readFileSync(file, "utf8");

function fixture(t) {
	const root = realpathSync(mkdtempSync(join(tmpdir(), "broccoli-collect-test-")));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	return root;
}

function run(root, args, status = 0) {
	const result = spawnSync(process.execPath, [cli, ...args], { cwd: root, encoding: "utf8" });
	assert.equal(result.status, status, result.stderr + result.stdout);
	return result.stdout + result.stderr;
}

function snapshot(events = 1) {
	return { version: 1, tasks: 1, groups: [
		{ signal: "workflow.block", stage: "discovery", events, tasks: 1 },
	] };
}

function event(step = 1) {
	return { at: "2026-12-20T01:02:03.000Z", task: "secret-task", source: "workflow",
		category: "friction", pattern: "workflow.block", stage: "discovery", step };
}

function writeEvents(root, events) {
	writeFileSync(journal(root), events.map((entry) => JSON.stringify(entry) + "\n").join(""));
}

function project(root, name) {
	const path = join(root, name);
	mkdirSync(join(path, ".work"), { recursive: true });
	mkdirSync(join(path, ".agents/scripts"), { recursive: true });
	writeFileSync(join(path, ".agents/VERSION"), "0.3.1\n");
	writeEvents(path, [event()]);
	return path;
}

test("collect reads each connected source once and refreshes its anonymous snapshot", (t) => {
	const root = fixture(t);
	const first = project(root, "secret-project");
	const second = project(root, "another project");
	const alias = join(root, "alias");
	symlinkSync(first, alias);
	const note = { ...event(), source: "explicit", category: "correction",
		pattern: "secret.key", observation: "secret note" };
	writeEvents(first, [event(), event(), note, { ...event(), source: "synthetic" }]);
	const privateLog = read(journal(first));
	mkdirSync(join(first, ".work/feedback-imports"));
	writeFileSync(snapshotFile(first, 1), JSON.stringify(snapshot(99)));
	writeFileSync(join(first, ".agents/scripts/feedback.mjs"), 'throw new Error("source script executed");\n');
	writeFileSync(join(first, "package.json"), JSON.stringify({
		scripts: { feedback: "node .agents/scripts/feedback.mjs" },
	}));
	const workFiles = readdirSync(join(first, ".work")).sort();

	run(root, ["connect", "secret-project"]);
	run(root, ["connect", alias]);
	// On a case-insensitive volume both spellings point at the same checkout.
	if (existsSync(join(root, "SECRET-PROJECT"))) run(root, ["connect", "SECRET-PROJECT"]);
	run(root, ["connect", second]);
	assert.match(run(root, ["list"]), /secret-project/);
	const output = run(root, ["collect"]);
	assert.doesNotMatch(output, /secret|another project|source script executed/);
	const slot1 = read(snapshotFile(root, 1));
	const slot2 = read(snapshotFile(root, 2));
	assert.doesNotMatch(slot1 + slot2, /secret|another project|2026/);
	assert.deepEqual(JSON.parse(slot1), { version: 1, tasks: 1, groups: [
		{ signal: "note.correction", stage: "all", events: 1, tasks: 1 },
		...snapshot().groups,
	] });
	assert.deepEqual(JSON.parse(slot2), snapshot());
	assert.equal(existsSync(snapshotFile(root, 3)), false);
	assert.match(run(root, ["review"]), /2 slots · workflow\.block/);
	assert.equal(read(journal(first)), privateLog);
	assert.deepEqual(readdirSync(join(first, ".work")).sort(), workFiles);

	run(root, ["collect"]);
	assert.equal(read(snapshotFile(root, 1)), slot1);
	assert.equal(read(snapshotFile(root, 2)), slot2);
	writeEvents(second, [event(), event(2)]);
	run(root, ["collect"]);
	assert.equal(read(snapshotFile(root, 1)), slot1);
	assert.deepEqual(JSON.parse(read(snapshotFile(root, 2))), snapshot(2));
	assert.equal(existsSync(journal(root)), false);
});

test("collect preserves manual slots and good data while continuing past a broken source", (t) => {
	const root = fixture(t);
	const first = project(root, "secret-project");
	const second = project(root, "remaining");
	const manual = join(root, "manual.json");
	writeFileSync(manual, JSON.stringify(snapshot(9)));
	run(root, ["import", manual, "--slot", "1"]);
	const manualBefore = read(snapshotFile(root, 1));
	run(root, ["connect", first]);
	run(root, ["connect", second, "--slot", "4"]);
	run(root, ["collect"]);
	const firstBefore = read(snapshotFile(root, 2));
	run(root, ["import", manual, "--slot", "2"], 1);
	assert.equal(read(snapshotFile(root, 2)), firstBefore);

	writeFileSync(journal(first), JSON.stringify(event(2)) + '\n{"secret note":');
	writeEvents(second, [event(), event(2)]);
	const output = run(root, ["collect"], 1);
	assert.match(output, /slot\s+2/i);
	assert.doesNotMatch(output, /secret/);
	assert.equal(read(snapshotFile(root, 1)), manualBefore);
	assert.equal(read(snapshotFile(root, 2)), firstBefore);
	assert.deepEqual(JSON.parse(read(snapshotFile(root, 4))), snapshot(2));

	rmSync(journal(first));
	run(root, ["collect"], 1);
	assert.equal(read(snapshotFile(root, 2)), firstBefore);
	run(root, ["disconnect", "2"]);
	assert.equal(existsSync(snapshotFile(root, 2)), false);
	run(root, ["collect"]);
	assert.equal(existsSync(snapshotFile(root, 2)), false);
	assert.equal(read(snapshotFile(root, 1)), manualBefore);
	assert.deepEqual(JSON.parse(read(snapshotFile(root, 4))), snapshot(2));
});

test("collect accepts an empty registry and refuses a redirected journal", (t) => {
	const root = fixture(t);
	run(root, ["collect"]);
	const first = project(root, "source");
	const second = project(root, "unconnected");
	run(root, ["connect", first]);
	run(root, ["collect"]);
	const previous = read(snapshotFile(root, 1));

	writeEvents(second, [event(), event(2)]);
	rmSync(journal(first));
	symlinkSync(journal(second), journal(first));
	run(root, ["collect"], 1);
	assert.equal(read(snapshotFile(root, 1)), previous);
	assert.equal(existsSync(snapshotFile(root, 2)), false);
});

test("collect waits for a newly connected project to record its first event", (t) => {
	const root = fixture(t);
	const source = project(root, "source");
	rmSync(join(source, ".work"), { recursive: true });
	run(root, ["connect", source]);
	assert.match(run(root, ["collect"]), /slot\s+1.*waiting/i);
	assert.equal(existsSync(join(source, ".work")), false);
	assert.equal(existsSync(snapshotFile(root, 1)), false);

	mkdirSync(join(source, ".work"));
	writeEvents(source, [event()]);
	run(root, ["collect"]);
	assert.deepEqual(JSON.parse(read(snapshotFile(root, 1))), snapshot());
});

test("a busy or invalid registry cannot silently redirect a refresh", (t) => {
	const root = fixture(t);
	const source = project(root, "source");
	run(root, ["connect", source]);
	run(root, ["collect"]);
	const before = read(snapshotFile(root, 1));
	const registry = join(root, ".work/feedback-projects.json");
	const lock = join(root, ".work/feedback-projects.lock");
	writeFileSync(lock, "other writer");
	run(root, ["disconnect", "1"], 1);
	assert.equal(read(lock), "other writer");
	rmSync(lock);
	writeFileSync(registry, '{"1":"secret-relative-path"}');
	assert.doesNotMatch(run(root, ["collect"], 1), /secret-relative-path/);
	assert.equal(read(snapshotFile(root, 1)), before);
	assert.equal(existsSync(lock), false);
});
