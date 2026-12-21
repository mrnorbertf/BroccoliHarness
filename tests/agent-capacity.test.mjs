import { once } from "node:events";
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { promisify } from "node:util";

async function fixture(t) {
	const root = mkdtempSync(join(tmpdir(), "capacity-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const cwd = join(root, "project");
	execFileSync(process.execPath, [resolve("scripts/broccoli.mjs"), "create", "project"], { cwd: root });
	mkdirSync(join(cwd, "node_modules"));
	for (const name of ["yaml", "smol-toml"])
		symlinkSync(resolve("node_modules", name), join(cwd, "node_modules", name), "dir");
	mkdirSync(join(cwd, ".work"), { recursive: true });
	writeFileSync(join(cwd, ".work/specialist-limit"), "1\n");
	const run = async (...args) => (await promisify(execFile)(process.execPath,
		[".agents/scripts/workflow.mjs", ...args], { cwd })).stdout;
	const work = id => run("work", id, "worker", "implementer", "Edit");
	const read = async id => JSON.parse(await run("handoff", id));
	await Promise.all(["one", "two", "three"].map(id =>
		run("start", id, "adaptive", "Fix typo", "--worktree", "off", "--mode", "auto")));
	return { cwd, run, work, read };
}

test("[adaptive-delivery] Workflows share specialist slots and resume in queue order", async t => {
	const { run, work, read } = await fixture(t);
	const ids = ["one", "two"];
	const results = await Promise.allSettled(ids.map(work));
	assert.equal(results.filter(row => row.status === "fulfilled").length, 1);
	const [active, waiting] = results[0].status === "fulfilled" ? ids : ids.reverse();
	await assert.rejects(work(waiting), /Queued.*position 1/);
	await assert.rejects(work("three"), /Queued.*position 2/);
	await run("work", "three", "lead", "implementer", "Coordinate");
	await run("finish", active, "worker", "Done");
	await assert.rejects(work("three"), /Queued.*position 2/);
	await work(waiting);
	assert.equal((await read(waiting)).crew[0].action, "work");
	await run("cancel", waiting, "worker", "Stopped");
	await work("three");
});

test("[adaptive-delivery] Stale or duplicate reservations cannot consume specialist slots", async t => {
	const { run, work, read } = await fixture(t);
	await work("one");
	assert.match(await work("one"), /Already recorded/);
	await assert.rejects(work("two"), /Queued/);
	const { stage, attempt, revision } = await read("three");
	const event = (result = "Edit") => run("event", "three", JSON.stringify({
		id: "launch", stage, attempt, revision, agent: "other", role: "implementer", action: "work", result,
	}));
	await assert.rejects(event(), /Queued.*position 2/);
	await assert.rejects(event("Changed"), /Conflicting/);
	await run("block", "two", "Abandoned");
	await run("block", "one", "Failed");
	await event();
	assert.match(await event(), /Already recorded/);
	await run("resume", "one", "Retry");
	await assert.rejects(work("one"), /Queued.*position 1/);
	await run("event", "three", JSON.stringify({
		id: "stop", stage, attempt, agent: "other", action: "cancel", result: "Stopped",
	}));
	await work("one");
});

test("Withdraw abandoned requests and protect review eligibility", async t => {
	const { run, work, read } = await fixture(t);
	await work("one");
	await assert.rejects(work("two"), /Queued/);
	await assert.rejects(work("three"), /Queued/);
	assert.match(await run("cancel", "two", "worker", "Withdraw"), /withdrawn/);
	await run("finish", "one", "worker", "Done");
	for (const agent of ["worker", "lead"])
		await assert.rejects(run("work", "one", agent, "reviewer", "Review"), /independent/);
	await work("three");
	assert.deepEqual((await read("two")).crew, []);
});

test("Await a client launch across release and reject conflicting manual launches", async t => {
	const { run, work, read } = await fixture(t);
	await work("one");
	await assert.rejects(run("work", "one", "worker", "implementer", "Other"), /Conflicting active/);
	const { stage, attempt, revision } = await read("two");
	const waiting = run("event", "two", JSON.stringify({
		id: "client", stage, attempt, revision, agent: "other", action: "work", role: "analyst", result: "Inspect",
	}), "--wait", "20");
	await new Promise(resolve => setTimeout(resolve, 850));
	assert.deepEqual((await read("two")).crew, []);
	await run("finish", "one", "worker", "Done");
	await waiting;
	assert.equal((await read("two")).crew[0].action, "work");
});

test("Reject linked local queue and lock files before writing", async t => {
	const { cwd, work } = await fixture(t);
	for (const name of ["specialist-queue.json", "specialists.sqlite"]) {
		const path = join(cwd, ".work", name);
		rmSync(path, { force: true });
		symlinkSync("specialist-limit", path);
		await assert.rejects(work("one"), /regular local file/);
		rmSync(path);
	}
	await work("one");
});

test("Queued event IDs cannot be reused by other client actions", async t => {
	const { run, work, read } = await fixture(t);
	await work("one");
	const { stage, attempt, revision } = await read("two");
	const emit = (action, agent, role) => run("event", "two", JSON.stringify({
		id: "pending", stage, attempt, revision, action, agent, role, result: "Edit",
	}));
	await assert.rejects(emit("work", "other", "implementer"), /Queued/);
	for (const action of ["block", "pass", "work"])
		await assert.rejects(emit(action, "lead", "implementer"), /Conflicting/);
});

test("A withdrawn waiter cannot claim a replacement launch", async t => {
	const { cwd, run, work } = await fixture(t);
	await work("one");
	const child = execFile(process.execPath, [".agents/scripts/workflow.mjs", "work", "two",
		"worker", "implementer", "Edit", "--wait", "20"], { cwd });
	t.after(() => child.kill("SIGKILL"));
	let errors = "";
	child.stderr.on("data", data => { errors += data; });
	const closed = once(child, "close");
	await once(child.stderr, "data");
	child.kill("SIGSTOP");
	try {
		await run("cancel", "two", "worker", "Withdraw");
		await run("finish", "one", "worker", "Done");
		await work("two");
	} finally { child.kill("SIGCONT"); }
	assert.equal((await closed)[0], 1);
	assert.match(errors, /withdrawn or stale/);
});

test("A queued manual request loses its place when the task branch changes", async t => {
	const { cwd, run, work } = await fixture(t);
	const git = (...args) => execFileSync("git", ["-c", "user.name=Fixture", "-c",
		"user.email=test@example.invalid", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", ...args], { cwd });
	git("init", "-b", "main");
	git("add", ".");
	git("commit", "-m", "Fixture");
	await run("start", "four", "adaptive", "Fix typo", "--mode", "auto");
	await work("one");
	await assert.rejects(work("four"), /Queued/);
	git("-C", ".work/trees/four", "switch", "--detach");
	await run("finish", "one", "worker", "Done");
	await work("two");
});
