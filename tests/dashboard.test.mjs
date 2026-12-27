import test from "node:test";
import assert from "node:assert/strict";
import {
	mkdtempSync,
	mkdirSync,
	readFileSync,
	writeFileSync,
	rmSync,
	symlinkSync,
	existsSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { stringify } from "yaml";
import { board, dashboard } from "../.agents/scripts/dashboard.mjs";
import { writeReport } from "../.agents/scripts/report.mjs";
import { once } from "node:events";

test("project hooks and local server isolate tasks and omit private payloads", async (t) => {
	const root = process.cwd();
	const temp = mkdtempSync(join(tmpdir(), "broccoli-board-"));
	const cwd = join(temp, "demo");
	t.after(() => {
		process.chdir(root);
		rmSync(temp, { recursive: true, force: true });
	});
	execFileSync(process.execPath, [
		"scripts/broccoli.mjs",
		"create",
		"demo",
		"--out",
		cwd,
	]);
	process.chdir(cwd);
	symlinkSync(join(root, "node_modules"), "node_modules", "dir");
	const config = JSON.parse(readFileSync(".codex/hooks.json", "utf8"));
	const run = (...args) =>
		execFileSync(
			process.execPath,
			[resolve(".agents/scripts/workflow.mjs"), ...args],
			{ env: { ...process.env, CODEX_THREAD_ID: "private-session" } },
		);
	function emit(hook_event_name, extra = {}) {
		const cmd = config.hooks[hook_event_name][0].hooks[0].command;
		const input = JSON.stringify({
			session_id: "private-session",
			agent_id: "worker",
			agent_type: "broccoli_analyst",
			hook_event_name,
			tool_name: "Bash",
			tool_input: "private-input",
			tool_response: "private-result",
			last_assistant_message: "private-message",
			...extra,
		});
		assert.equal(
			execFileSync(process.execPath, [cmd.split(" ")[1]], {
				input,
				encoding: "utf8",
			}).trim(),
			"{}",
		);
	}
	const server = dashboard().listen(0, "127.0.0.1");
	t.after(() => server.close());
	await once(server, "listening");
	const base = "http://127.0.0.1:" + server.address().port;
	// The fixture runs synchronous CLI processes between requests. Never reuse an idle socket.
	const request = (path, options = {}) => fetch(base + path, {
		...options,
		headers: { ...options.headers, Connection: "close" },
	});
	const get = async () => (await request("/api/tasks")).json();
	assert.deepEqual(await get(), { tasks: [], errors: [] });
	assert.equal((await request("/.work/demo.yaml")).status, 404);
	assert.equal(
		(await request("/api/tasks", { method: "POST" })).status,
		405,
	);
	assert.equal(
		(
			await request("/api/tasks", {
				headers: { Origin: "https://example.org" },
			})
		).status,
		403,
	);
	run("start", "demo", "feature", "goal");
	emit("SubagentStart", { session_id: "another" });
	assert.equal(existsSync(".work/demo.events"), false);
	emit("SubagentStart", { model: "gpt-6-luna" });
	run("work", "demo", "worker", "analyst", "check A");
	emit("PreToolUse");
	let task = (await get()).tasks[0];
	assert.equal(task.crew.length, 1);
	assert.equal(task.crew[0].confirmed, true);
	assert.deepEqual(task.crew[0].models, ["gpt-6-luna"]);
	assert.equal(task.crew[0].chat, 1);
	emit("PreToolUse", { model: "private name with spaces" });
	assert.equal(task.crew[0].result, "check A");
	assert.match(task.crew[0].tool, /Terminal/);
	emit("PostToolUse");
	emit("SubagentStop");
	task = (await get()).tasks[0];
	assert.equal(task.crew[0].action, "stop");
	assert.doesNotMatch(
		JSON.stringify(task) + readFileSync(".work/demo.events", "utf8"),
		/private-|revision/,
	);
	run("finish", "demo", "worker", "scenarios");
	await t.test("agent paths remain distinct from each other and short IDs", async () => {
		for (const agent of ["/root/map", "/root/sub/map", "map"]) {
			run("work", "demo", agent, "explorer", "trace");
			emit("PreToolUse", { agent_id: agent });
		}
		emit("PreToolUse", { agent_id: "/root/../map" });
		const { crew } = (await get()).tasks[0];
		assert.equal(crew.length, 4);
		for (const agent of ["/root/map", "/root/sub/map", "map"]) {
			assert.match(crew.find((job) => job.agent === agent).tool, /Terminal/);
			run("finish", "demo", agent, "traced");
		}
	});
	run("pass", "demo", "done");
	assert.deepEqual((await get()).tasks[0].crew, []);
	run("work", "demo", "lead", "analyst", "check");
	emit("PreToolUse", { agent_id: null, agent_type: null, model: "gpt-6" });
	run("finish", "demo", "lead", "checked");
	run("back", "demo", "discovery", "revise");
	run("work", "demo", "worker", "analyst", "recheck");
	emit("SubagentStart", { agent_id: null });
	emit("PreToolUse", { tool_name: "spawn_agent" });
	const revisited = (await get()).tasks[0];
	assert.equal(revisited.crew.length, 1);
	assert.equal(revisited.crew[0].confirmed, false);
	assert.deepEqual(revisited.crew[0].models, []);
	const previous = revisited.stages[0].participants.find(j => j.agent === "worker");
	assert.equal(previous.confirmed, true);
	assert.deepEqual(previous.models, ["gpt-6-luna"]);
	assert.equal(previous.chat, revisited.stages[1].participants[0].chat);
	assert.deepEqual(revisited.stages[1].participants[0].models, ["gpt-6"]);
	assert.doesNotMatch(JSON.stringify(revisited) + readFileSync(".work/demo.events","utf8"), /private[- ]/);
	run("start", "second", "feature", "another task");
	emit("SubagentStart");
	assert.equal(existsSync(".work/second.events"), false);
	writeFileSync(".work/broken.yaml", "[");
	symlinkSync("demo.yaml", ".work/link.yaml");
	const board = await get();
	assert.equal(board.tasks.length, 2);
	assert.deepEqual(board.errors.sort(), ["broken", "link"]);
	await t.test("a malformed task is isolated and recovers on repair", async () => {
		const original = readFileSync(".work/demo.yaml", "utf8");
		const event = { at: new Date().toISOString(), stage: "discovery", action: "start", result: "goal" };
		for (const invalid of [
			{ history: [] },
			{ history: [{ ...event, at: undefined }] },
			{ history: [{ ...event, at: "invalid" }] },
			{ goal: { title: "demo" } },
			{ history: [{ ...event, result: { note: "ok" } }] },
			{ history: [{ ...event, role: {} }] },
		]) {
			writeFileSync(".work/demo.yaml", JSON.stringify({
				version: 1, change: "demo", route: "feature", stage: "requirements",
				status: "active", goal: "goal", history: [event], ...invalid,
			}));
			const response = await request("/api/tasks");
			assert.equal(response.status, 200);
			const data = await response.json();
			assert.deepEqual(data.tasks.map((task) => task.id), ["second"]);
			assert.deepEqual(data.errors.sort(), ["broken", "demo", "link"]);
		}
		writeFileSync(".work/second.events", JSON.stringify({ ...event, result: {} }) + "\n");
		const second = (await get()).tasks.find((task) => task.id === "second");
		assert.equal(second.events.length, 1);
		writeFileSync(".work/demo.yaml", original);
		assert.equal((await get()).tasks.length, 2);
	});

	run("start", "local", "bugfix", "Small fix", "--mode", "solo", "--size", "small");
	const local = async () => (await get()).tasks.find(task => task.id === "local");
	assert.deepEqual((await local()).stages.map(stage => stage.name), ["implement", "verify", "deliver"]);
	assert.deepEqual((await local()).crew, []);
	run("back", "local", "design", "Scope expanded");
	assert.deepEqual((await local()).stages.map(stage => stage.name),
		["diagnose", "design", "implement", "verify", "deliver"]);
});

test("completed stages retain independent chat and launch evidence beyond the activity window", async () => {
	const { stageExecution } = await import("../.agents/scripts/execution.mjs");
	const stages = [{ name: "design" }, { name: "implement" }];
	const base = {
		agent: "lead", role: "architect", stage: "design", attempt: 1,
		context: "abcdabcdabcdabcd", action: "work", current: false,
	};
	const child = { ...base, agent: "/root/a" };
	const events = [
		{ ...base },
		{ ...base, role: "reviewer" },
		{ ...child, codex: true, action: "spawn", model: "first" },
		{ ...child, codex: true, action: "tool", model: "second" },
		...Array.from({ length: 110 }, () => ({ ...child, codex: true, action: "tool" })),
		{ ...child, context: "1111222233334444" },
		{ ...base, stage: "implement", role: "implementer", attempt: 2 },
		{ ...child, stage: "implement", context: undefined, attempt: 2 },
	];
	const result = stageExecution(stages, events);
	assert.deepEqual(result.crew, []);
	assert.equal(result.execution.chats, 2);
	assert.equal(result.execution.confirmed, 1);
	const [lead, first, other] = stages[0].participants;
	assert.deepEqual(lead.roles, ["architect", "reviewer"]);
	assert.equal(lead.chat, stages[1].participants[0].chat);
	assert.deepEqual(first.models, ["first", "second"]);
	assert.equal(first.confirmed, true);
	assert.notEqual(first.chat, other.chat);
	assert.equal(other.confirmed, false);
	assert.equal(stages[1].participants[1].chat, undefined);
	assert.doesNotMatch(JSON.stringify({ stages, events, result }), /abcdabcd|11112222/);
});

test("closing an assignment from another chat does not create a second worker", async () => {
	const { stageExecution } = await import("../.agents/scripts/execution.mjs");
	const stages = [{ name: "verify" }];
	const base = { stage: "verify", agent: "review", attempt: 1, current: true };
	const { crew } = stageExecution(stages, [
		{ ...base, action: "work" },
		{ ...base, action: "finish", context: "abcdabcdabcdabcd", result: "Accepted" },
	]);
	assert.equal(crew.length, 1);
	assert.equal(crew[0].chat, undefined);
	assert.equal(crew[0].result, "Accepted");
	assert.equal(crew[0].confirmed, false);
});

test("recorded verification keeps timings separate from implementation and accepts legacy events", (t) => {
	const root = process.cwd();
	const temp = mkdtempSync(join(tmpdir(), "broccoli-timing-"));
	t.after(() => {
		process.chdir(root);
		rmSync(temp, { recursive: true, force: true });
	});
	execFileSync(process.execPath, ["scripts/broccoli.mjs", "create", "demo", "--out", join(temp, "demo")]);
	process.chdir(join(temp, "demo"));
	const timing = {
		level: "focused", reason: "Documentation changed", durationMs: 200,
		steps: [{ name: "Artifacts", durationMs: 0, status: "reused" }],
	};
	const event = (second, stage, action, extras = {}) => ({
		at: new Date(Date.UTC(2026, 0, 1, 0, 0, second)).toISOString(),
		stage, action, result: "Fixture", ...extras,
	});
	const history = [
		event(0, "design", "pass"),
		event(10, "implement", "block", { status: "blocked" }),
		event(30, "implement", "resume"),
		event(45, "implement", "pass"),
		event(46, "verify", "verify"),
		event(47, "verify", "verify", { verification: { ...timing, durationMs: -1 } }),
		event(52, "verify", "verify", { verification: { ...timing, durationMs: 5000 } }),
		event(53, "verify", "verify", { verification: timing }),
	];
	const state = { version: 1, change: "demo", stage: "deliver", route: "improvement",
		goal: "Demo", status: "active", history };
	mkdirSync(".work", { recursive: true });
	writeFileSync(".work/demo.yaml", stringify(state));
	const { tasks: [task], errors } = board();
	assert.deepEqual(errors, []);
	assert.deepEqual(task.timing, {
		implementationMs: 25000,
		verificationMs: 5200,
		attempts: 2,
		latest: timing,
	});
	assert.deepEqual(task.events[0].verification, timing);
	assert.equal(task.events[2].verification, undefined);
	assert.equal(task.events[3].verification, undefined);
	writeReport(state);
	const report = readFileSync(".work/reports/demo/report.md", "utf8");
	assert.match(report, /Focused · 200 ms/);
	assert.match(report, /Artifacts · reused · 0 ms/);
});
