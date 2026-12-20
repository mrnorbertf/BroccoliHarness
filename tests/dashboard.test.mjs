import test from "node:test";
import assert from "node:assert/strict";
import {
	mkdtempSync,
	readFileSync,
	writeFileSync,
	rmSync,
	symlinkSync,
	existsSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { dashboard } from "../.agents/scripts/dashboard.mjs";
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
	emit("SubagentStart");
	run("work", "demo", "worker", "analyst", "check A");
	emit("PreToolUse");
	let task = (await get()).tasks[0];
	assert.equal(task.crew.length, 1);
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
});
