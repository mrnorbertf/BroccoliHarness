import { createHash } from "node:crypto";
import { handoff } from "../.agents/scripts/adaptive-runtime.mjs";
import { taskContext } from "../.agents/scripts/task-context.mjs";
import { trialContext, verdict } from "../scripts/mode-evals.mjs";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { parse } from "yaml";
import { checkAssignments } from "../.agents/scripts/role-plan.mjs";

function fixture(t, git = true, mode = "solo") {
	const dir = mkdtempSync(join(tmpdir(), "adaptive-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const cwd = join(dir, "project");
	execFileSync(process.execPath, [resolve("scripts/broccoli.mjs"), "create", "project"], { cwd: dir });
	mkdirSync(join(cwd, "node_modules"));
	for (const name of ["yaml", "smol-toml"])
		symlinkSync(resolve("node_modules", name), join(cwd, "node_modules", name), "dir");
	if (git) for (const args of [["init", "-b", "main"], ["add", "."], ["commit", "-m", "Fixture"]])
		execFileSync("git", ["-c", "user.name=Fixture", "-c", "user.email=test@example.invalid",
			"-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", ...args], { cwd });
	function invoke(expected, action, ...args) {
		const result = spawnSync(process.execPath, [".agents/scripts/workflow.mjs", action, "demo", ...args],
			{ cwd, encoding: "utf8" });
		assert.equal(result.status, expected, result.stdout + result.stderr);
		return result.stdout + result.stderr;
	}
	const run = invoke.bind(null, 0);
	run("start", "adaptive", "Fix a typo in README", "--worktree", "off", "--mode", mode, "--size", "small");
	return { cwd, run, reject: invoke.bind(null, 1),
		state: () => parse(readFileSync(join(cwd, ".work/demo.yaml"), "utf8")) };
}

test("[adaptive-workflows] Replan without weakening gates", t => {
	const { cwd, run, reject, state } = fixture(t);
	assert.equal(state().stage, "implement");
	const file = join(cwd, "permissions.rs");
	writeFileSync(file, "// new permission checks");
	assert.match(reject("pass", "done"), /replan/);
	run("replan", "Permissions touched");
	const expanded = state();
	assert.equal(expanded.adaptive.risk, "high");
	assert.ok(expanded.roles.includes("reviewer"));
	assert.ok(expanded.adaptive.gates.includes("permissions"));
	assert.notEqual(expanded.stage, "implement");
	rmSync(file);
	run("replan", "Permissions changed elsewhere");
	assert.deepEqual(state().adaptive.gates, expanded.adaptive.gates);
	assert.equal(state().mode, "solo");
});

test("[adaptive-workflows] Replay client events safely", t => {
	const { run, reject, state } = fixture(t);
	const { stage, attempt, revision } = JSON.parse(run("handoff"));
	const event = { stage, attempt, revision, id: "worker:1", agent: "lead", action: "work", role: "implementer", result: "Fix typo" };
	const emit = (patch, command = run) => command("event", JSON.stringify({ ...event, ...patch }));
	emit({});
	assert.match(emit({}), /Already recorded/);
	assert.match(emit({ result: "changed" }, reject), /Conflicting/);
	assert.match(emit({ action: "pass", id: "early" }, reject), /Close all/);
	emit({ action: "finish", id: "worker:2", result: "Fixed typo" });
	assert.match(emit({ action: "stop", id: "stop" }, reject), /Unsupported/);
	assert.match(emit({ action: "pass", id: "old", revision: "old" }, reject), /revision/);
	const advance = { action: "pass", id: "complete", result: "Checked typo" };
	assert.match(emit({ ...advance, agent: "specialist" }, reject), /Only the lead/);
	emit(advance);
	emit(advance);
	assert.equal(state().stage, "verify");
	assert.equal(state().history.length, 4);
	assert.match(emit({ ...advance, id: "again" }, reject), /Stale/);
	run("block", "Missing dependency");
	assert.equal(JSON.parse(run("handoff")).last, "Missing dependency");
	run("resume", "Restored dependency");
	assert.equal(state().stage, "verify");
});

test("Adaptive manual planning works before Git initialization", t => {
	const { run, state } = fixture(t, false);
	run("pass", "Checked typo");
	assert.equal(state().stage, "verify");
});

test("Adaptive reviewer cannot be the lead, implementer or an unpaired client result", () => {
	const check = (agent, observed) => checkAssignments({ mode: "auto", adaptive: {}, stage: "verify",
		roles: ["reviewer"], history: [
			{ action: "work", role: "implementer", agent: "writer", eventId: "1" }, { action: "pass" },
			{ action: "work", role: "reviewer", agent, revision: "sha", eventId: observed && "2" },
			{ action: "finish", role: "reviewer", agent, revision: "sha", eventId: "3" },
		] }, "sha");
	for (const actor of ["lead", "writer"]) assert.throws(() => check(actor, true), /reviewer/);
	assert.throws(() => check("reader", false), /reviewer/);
	check("reader", true);
});

test("Adaptive review matches observed launch and stop in the current attempt", t => {
	const cwd = mkdtempSync(join(tmpdir(), "observed-review-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	mkdirSync(join(cwd, ".work"));
	const previous = process.cwd();
	process.chdir(cwd);
	try {
		const agent = { agent: "reader", role: "reviewer", revision: "sha", context: "session" };
		const state = { change: "demo", adaptive: {}, stage: "verify", roles: ["reviewer"],
			history: [{ action: "pass" }, { ...agent, action: "work" }, { ...agent, action: "finish" }] };
		const observed = { ...agent, stage: "verify", attempt: 0, action: "spawn" };
		const stop = { ...observed, action: "stop" };
		const review = launch => {
			writeFileSync(".work/demo.events", [launch, stop].map(e => JSON.stringify(e)).join("\n"));
			checkAssignments(state, "sha");
		};
		for (const patch of [{ context: "other" }, { agent: "invented" }, { attempt: 2 }, { role: "qa" }])
			assert.throws(() => review({ ...observed, ...patch }), /reviewer/);
		review(observed);
	} finally { process.chdir(previous); }
});

test("Client stream resumes a partial batch, rejects a bare stop and guards writer recovery", t => {
	const { run, state, cwd } = fixture(t, true, "auto");
	const { stage, attempt, revision } = JSON.parse(run("handoff"));
	const base = { change: "demo", stage, attempt, revision, agent_id: "/root/inspector" };
	const launch = { ...base, hook_event_name: "SubagentStart", event_id: "a", agent_type: "broccoli_explorer", prompt: "sensitive" };
	const cancelled = { ...base, type: "SubagentCancelled", event_id: "b", result: "Interrupted" };
	const complete = { ...base, type: "SubagentCompleted", event_id: "d", launch_id: "c", result: "Checked typo" };
	const accepted = { ...base, agent_id: "lead", type: "StageSatisfied", event_id: "e", result: "Lead checked correction" };
	const batch = [launch, cancelled, { ...launch, event_id: "c" }, complete, accepted];
	function bridge(expected, rows, ...args) {
		const command = rows ? ["stream", "demo"] : ["recover", "demo", ...args];
		const result = spawnSync(process.execPath, [".agents/scripts/adaptive-runtime.mjs", ...command], {
			cwd, encoding: "utf8", input: rows?.map(row => JSON.stringify(row)).join("\n"),
		});
		assert.equal(result.status, expected, result.stdout + result.stderr);
		return result.stderr;
	}
	assert.match(bridge(1, [launch, { ...complete, type: "SubagentStop" }]), /Unsupported/);
	assert.equal(state().history.length, 2);
	assert.ok(!JSON.stringify(state()).includes("sensitive"));
	const writer = join(cwd, ".work/demo.writer");
	writeFileSync(writer, String(process.pid));
	assert.match(bridge(1, null, String(process.pid)), /still active/);
	const dead = spawnSync(process.execPath, ["-e", ""]).pid;
	writeFileSync(writer, String(dead));
	assert.match(bridge(1, null, String(process.pid)), /Writer changed/);
	bridge(0, null, String(dead));
	bridge(0, batch);
	bridge(0, batch);
	assert.equal(state().history.length, 6);
	assert.notEqual(state().stage, stage);
	assert.match(bridge(1, [{ ...accepted, event_id: "f" }]), /Stale/);
	assert.match(bridge(1, [{ ...accepted, change: "other" }]), /Wrong task/);
});

test("Late outcomes cannot close a restarted client or manual review", t => {
	const { run, reject } = fixture(t, true, "auto");
	while (JSON.parse(run("handoff")).stage !== "verify") run("pass", "Checked stage");
	const { stage, attempt, revision } = JSON.parse(run("handoff"));
	const send = (id, action, extra = {}, cli = run) => cli("event", JSON.stringify({
		id, stage, attempt, revision, action, agent: "alice", role: "reviewer", result: "Reviewed", ...extra,
	}));
	send("first", "work");
	send("cancel", "cancel");
	send("second", "work");
	assert.match(send("late", "finish", {}, reject), /launchId/);
	assert.match(send("stale", "cancel", { launchId: "first" }, reject), /launchId/);
	assert.match(send("qa", "finish", { launchId: "second", role: "qa" }, reject), /role differs/);
	send("valid", "finish", { launchId: "second" });
	run("work", "alice", "reviewer", "Manual retry");
	assert.match(send("late-again", "finish", { launchId: "second" }, reject), /client launch/);
	run("cancel", "alice", "Withdrawn");
});

test("[adaptive-execution] Execution records observed usage and timing", t => {
	const { run, reject, cwd, state } = fixture(t);
	const handoff = JSON.parse(run("handoff"));
	const { stage, attempt, revision } = handoff;
	const event = { stage, attempt, revision, id: "turn-1", action: "block", result: "Dependency unavailable" };
	const usage = { model: "gpt-5", inputTokens: 10, cachedInputTokens: 7, outputTokens: 4,
		waitMs: 0, elapsedMs: 15, costUsd: 0.02 };
	const emit = (values, command = run) => command("event", JSON.stringify({ ...event, usage: values }));
	for (const patch of [{ model: "raw text" }, { inputTokens: 1 }, { waitMs: -1 }, { costUsd: "0" },
		{ outputTokens: 1.5 }, { transcript: "secret" }]) assert.match(emit({ ...usage, ...patch }, reject), /usage/);
	emit(usage);
	assert.match(emit(Object.fromEntries(Object.entries(usage).reverse())), /Already recorded/);
	assert.match(emit({ ...usage, waitMs: 1 }, reject), /Conflicting/);
	assert.deepEqual(state().history.at(-1).usage, usage);
	run("resume", "Restored dependency");
	event.id = "turn-2";
	event.attempt = JSON.parse(run("handoff")).attempt;
	emit({ inputTokens: 3, outputTokens: 1 });
	run("report");
	const report = readFileSync(join(cwd, ".work/reports/demo/report.md"), "utf8");
	assert.match(report, /gpt-5 \| 10 \| 7 \| 4 \| 0 \| 15 \| 0.02/);
	assert.match(report, /13 \| 7 \(partial\) \| 5 \| 0 \(partial\)/);
});

test("[adaptive-execution] Unavailable usage and timing remain explicit without retaining transcripts", t => {
	const { run, cwd } = fixture(t);
	const ingest = input => spawnSync(process.execPath, [".agents/scripts/usage.mjs"], { cwd, input, encoding: "utf8" });
	const raw = '{"type":"item.completed","text":"secret"}\n' +
		'{"type":"turn.completed","usage":{"input_tokens":0,"cached_input_tokens":0,"output_tokens":4,"text":"secret"}}';
	const result = ingest(raw);
	assert.equal(result.status, 0, result.stderr);
	const usage = JSON.parse(result.stdout);
	assert.deepEqual(usage, { inputTokens: 0, cachedInputTokens: 0, outputTokens: 4 });
	for (const bad of ["secret", raw + "\n" + raw, '{"type":"turn.failed"}']) {
		const failed = ingest(bad);
		assert.equal(failed.status, 1);
		assert.doesNotMatch(failed.stderr + failed.stdout, /secret/);
	}
	const { stage, attempt, revision } = JSON.parse(run("handoff"));
	run("event", JSON.stringify({ stage, attempt, revision, id: "partial", action: "block", result: "Blocked", usage }));
	run("report");
	const report = readFileSync(join(cwd, ".work/reports/demo/report.md"), "utf8");
	assert.match(report, /unavailable \| 0 \| 0 \| 4 \| unavailable \| unavailable \| unavailable/);
	assert.doesNotMatch(report + readFileSync(join(cwd, ".work/demo.yaml"), "utf8"), /secret/);
});

test("Codex usage accepts recovered turns and reserves tokens for the final completion", () => {
	const ingest = (input, metadata = {}) => spawnSync(process.execPath,
		[".agents/scripts/usage.mjs", JSON.stringify(metadata)], { input, encoding: "utf8" });
	const recovered = '{"type":"error","message":"Reconnecting..."}\n{"type":"turn.completed"}';
	const result = ingest(recovered, { waitMs: 0 });
	assert.equal(result.status, 0, result.stderr);
	assert.deepEqual(JSON.parse(result.stdout), { waitMs: 0 });
	const completed = '{"type":"turn.completed","usage":{"input_tokens":10}}';
	for (const key of ["inputTokens", "cachedInputTokens", "outputTokens"])
		assert.equal(ingest(completed, { [key]: 2 }).status, 1);
	assert.equal(ingest('{"type":"turn.failed"}\n' + completed).status, 1);
	assert.equal(ingest('{"type":"error"}').status, 1);
	const pipeline = spawnSync("bash", ["-o", "pipefail", "-c",
		'if usage=$( (cat; exit 7) | "$1" .agents/scripts/usage.mjs); then echo "$usage"; else exit 1; fi',
		"test", process.execPath], { input: completed, encoding: "utf8" });
	assert.equal(pipeline.status, 1);
	assert.equal(pipeline.stdout, "");
});

test("[execution-cost] Reuse bounded scoped context across handoffs and mode evaluations", t => {
	const { cwd, run, reject } = fixture(t);
	const handoff = (...args) => JSON.parse(run("handoff", "--context", ...args));
	const first = handoff();
	assert.equal(first.context.reused, false);
	assert.ok(first.context.bytes <= 16384);
	assert.equal(first.context.content.goal, first.goal);
	run("pass", "Implemented and checked");
	const next = handoff(first.context.key);
	assert.equal(next.stage, "verify");
	assert.equal(next.context.reused, true);
	assert.equal(next.context.content, undefined);
	assert.equal(next.last, "Implemented and checked");
	assert.match(reject("handoff", "--context", "bad"), /KEY/);
	const guide = join(cwd, "AGENTS.md");
	writeFileSync(guide, readFileSync(guide, "utf8") + "\nUpdated guidance\n");
	const changed = handoff(first.context.key);
	assert.equal(changed.context.reused, false);
	assert.notEqual(changed.context.key, first.context.key);
	assert.equal(changed.stale, true);

	const spec = { files: ["AGENTS.md"], scope: "web" };
	const prefix = trialContext(cwd, spec, "Task");
	const cold = {}, warm = {};
	assert.equal(prefix(cold, changed.revision), prefix(warm, changed.revision));
	assert.equal(cold.context.reused, false);
	assert.equal(warm.context.reused, true);
	assert.equal(JSON.stringify(warm).includes("Updated guidance"), false);
	assert.equal(taskContext("id", "€".repeat(6000)).omitted, true);
});

test("[execution-cost] Refresh changed evidence and preserve independent verdicts", t => {
	const { cwd, state } = fixture(t);
	const task = state();
	task.stage = "verify";
	task.scope = ["web"];
	const fingerprint = createHash("sha256").update("example").digest("hex").slice(0, 16);
	task.adaptive.inputs.files = ["docs/sample.md"];
	writeFileSync(join(cwd, "docs/sample.md"), "example");
	writeFileSync(join(cwd, "docs/operations.md"),
		"- Reviewed lesson · web · Check the current layout · docs/sample.md#L1 · " + fingerprint + "\n");
	task.history.push({ stage: "verify", action: "finish", role: "qa", agent: "qa", result: "APPROVED" });
	const read = key => handoff(task, "candidate", cwd, key ? ["--context", key] : ["--context"]);
	const initial = read();
	assert.doesNotMatch(JSON.stringify(initial), /APPROVED/);
	assert.equal(initial.context.content.lessons.length, 1);
	task.scope = ["backend"];
	const backend = read(initial.context.key).context;
	assert.equal(backend.reused, false);
	assert.deepEqual(backend.content.lessons, []);
	task.scope = ["web"];
	writeFileSync(join(cwd, "docs/sample.md"), "new example");
	const changed = read(initial.context.key).context;
	assert.equal(changed.reused, false);
	assert.deepEqual(changed.content.lessons, []);
	task.history.push({ stage: "verify", action: "block", result: "Missing evidence" });
	assert.equal(read().last, "Missing evidence");

	const spec = { files: ["example.js"], scope: "web" };
	const file = join(cwd, spec.files[0]);
	writeFileSync(file, "before");
	const prefix = trialContext(cwd, spec, "Task");
	assert.match(prefix({}, "first"), /before/);
	writeFileSync(file, "after");
	const record = {};
	assert.match(prefix(record, "second"), /after/);
	assert.equal(record.context.reused, false);
	assert.equal(verdict("verify", "BLOCKED"), "declined");
	assert.equal(verdict("verify", "No decision"), "format");
});
