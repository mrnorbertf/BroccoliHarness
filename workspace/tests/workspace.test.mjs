import assert from "node:assert/strict";
import test from "node:test";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { execFileSync } from "node:child_process";
import {
	mkdirSync,
	writeFileSync,
	readFileSync,
	existsSync,
	mkdtempSync,
	rmSync,
	realpathSync,
	cpSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { setTimeout as wait } from "node:timers/promises";
import { openWorkspace } from "../service.mjs";
import { workflow, taskFile } from "../project.mjs";
import { server } from "../server.mjs";
const repo = resolve(import.meta.dirname, "../..");
const ids = Array.from({ length: 40 }, (_, i) => "task-" + (i + 1));
async function until(fn) {
	for (let i = 0; i < 50; i++) {
		if (fn()) return;
		await wait(50);
	}
	assert.fail("Timed out: " + fn);
}
function fixture(t) {
	const dir = realpathSync(mkdtempSync(join(tmpdir(), "workspace-")));
	const root = join(dir, "project");
	const directory = join(dir, "journal");
	mkdirSync(root);
	const before = process.cwd();
	process.chdir(root);
	for (const name of [".agents", ".codex"])
		cpSync(join(repo, name), name, { recursive: true, filter: (path) => !path.includes("/dist/") });
	for (const dep of ["smol-toml", "yaml"])
		cpSync(realpathSync(join(repo, "node_modules", dep)), join("node_modules", dep), {
			recursive: true,
		});
	// This fixture has no declared dependencies. Keep pnpm from rewriting
	// its temporary checkout during the verification command.
	writeFileSync("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
	writeFileSync(".gitignore", "node_modules\n.work/\n");
	writeFileSync(
		"package.json",
		JSON.stringify({
			version: "0.6.0",
			private: true,
			scripts: { "check:ci": "node --check .agents/scripts/workflow.mjs" },
		}),
	);
	writeFileSync(
		"ROADMAP.md",
		"# Work\n\n## Now\n\n## Next\n\n" +
			ids
				.map((id, i) => "- `" + id + "` " + (i >= 32 ? "(after task-1) " : "") + "Goal " + (i + 1))
				.join("\n") +
			"\n\n## Later\n\n## Ideas\n\n## Done\n",
	);
	const git = (...args) => execFileSync("git", args, { stdio: "pipe" });
	git("init", "-q");
	git("add", ".");
	git(
		"-c",
		"user.name=Fixture",
		"-c",
		"user.email=fixture@example.invalid",
		"commit",
		"-qm",
		"Initial",
	);
	const workers = [];
	async function launch({ cwd, onEvent, prompt, readOnly }) {
		const { promise, resolve } = Promise.withResolvers();
		const handle = {
			cwd,
			onEvent,
			prompt,
			readOnly,
			done: promise,
			resolve,
			async send(text) {
				onEvent({ type: "reply", text: "Acknowledged " + text });
			},
			async stop() {
				resolve({ ok: false });
			},
		};
		workers.push(handle);
		return handle;
	}
	const opts = { directory, launch };
	let svc = openWorkspace(opts);
	t.after(async () => {
		await svc.close();
		process.chdir(before);
		rmSync(dir, { force: true, recursive: true });
	});
	const snapshot = () => svc.snapshot();
	const get = (i = 0) => snapshot().tasks.find((x) => x.id === ids[i]);
	const payload = (action, args = {}) => ({
		requestId: randomUUID(),
		revision: snapshot().revision,
		action,
		...args,
	});
	const send = async (action, args) => {
		const result = await svc.dispatch(payload(action, args));
		assert.equal(result.error, undefined, JSON.stringify(result));
		return result;
	};
	const reopen = async () => {
		await svc.close();
		svc = openWorkspace(opts);
	};
	return { root, workers, svc, send, get, snapshot, payload, reopen, opts };
}
function ready(worker, id = ids[0], file = "feature.txt") {
	let cp = taskFile(worker.cwd, id);
	writeFileSync(join(worker.cwd, file), "candidate for " + id + "\n");
	while (cp.stage !== "verify") {
		workflow(worker.cwd, "pass", id, "Finished fixture " + cp.stage);
		cp = taskFile(worker.cwd, id);
	}
	worker.resolve({ ok: true });
}
test("[runner-compat] 40 goals: two questions, eight dependencies, three isolated runs, 27 queued, pause, answer, stop and restart", async (t) => {
	const { workers, send, get, snapshot, reopen, root } = fixture(t);
	assert.equal(snapshot().tasks.length, 40);
	assert(!existsSync(".work"));
	await send("limit", { limit: 3 });
	await send("start", { ids: ids.slice(30, 32), readOnly: true });
	await until(() => workers.length === 2);
	for (const worker of workers) {
		worker.onEvent({ type: "question", text: "Need an example" });
		worker.resolve({ ok: true });
	}
	await until(() => get(31).state === "blocked");
	await send("start", { ids: ids.filter((_, i) => ![30, 31].includes(i)) });
	await until(() => get(2).state === "running");
	const tasks = snapshot().tasks;
	assert.equal(tasks.filter((t) => t.state === "running").length, 3);
	assert.equal(tasks.filter((t) => t.state === "queued" && !t.waiting.length).length, 27);
	assert.equal(tasks.filter((t) => t.waiting.length).length, 8);
	assert.equal(tasks.filter((t) => t.state === "blocked").length, 2);
	assert.equal(new Set(workers.slice(2).map((w) => w.cwd)).size, 3);
	assert(!workers.slice(2).some((w) => w.cwd === root));
	await send("pause");
	await send("stop", { id: ids[0] });
	await send("answer", { id: ids[31], text: "Use synthetic records" });
	assert.equal(workers.length, 5);
	await reopen();
	assert.equal(snapshot().paused, true);
	assert.equal(get().state, "stopped");
	assert.equal(get(32).state, "queued");
	assert.equal(workers.length, 5);
});
test("authenticated session enforces host, origin, content type, stale preview and replay", async (t) => {
	const { svc, payload, workers, root } = fixture(t);
	const http = server(svc, "secret");
	http.listen(0, "127.0.0.1");
	await once(http, "listening");
	t.after(() => http.close());
	const base = "http://127.0.0.1:" + http.address().port;
	const headers = { authorization: "Bearer secret", origin: base, "content-type": "application/json" };
	const post = (body, h = headers) =>
		fetch(base + "/api/action", { method: "POST", body: JSON.stringify(body), headers: h });
	assert.equal((await fetch(base + "/api/state")).status, 401);
	const req = payload("start", { ids: [ids[0]] });
	assert.equal((await post(req, { ...headers, origin: "https://example.org" })).status, 403);
	assert.equal((await post(req, { ...headers, "content-type": "text/plain" })).status, 403);
	workflow(root, "start", ids[1], "feature", "Manual start");
	assert.equal((await post(req)).status, 409);
	assert.equal(workers.length, 0);
	assert.equal(svc.snapshot().manual, ids[1]);
	assert.equal((await post(payload("start", { ids: [ids[0]] }))).status, 409);
	const read = payload("start", { ids: [ids[0]], readOnly: true });
	assert.equal((await post(read)).status, 200);
	assert.equal((await post(read)).status, 200);
	assert.equal((await post({ ...read, ids: [ids[2]] })).status, 400);
	assert.equal(workers.length, 1);
	assert.equal(taskFile(root, ids[0]), null);
});
test("live reply, explicit revision mid-run and after verification, stale evidence, acceptance and dependency release", async (t) => {
	const { workers, svc, send, get, payload } = fixture(t);
	const id = ids[0];
	await send("start", { ids: [id, ids[32]] });
	await send("message", { id, text: "What is included?" });
	assert(get().messages.some((m) => m.kind === "reply"));
	assert.equal(get().version, 1);
	const checkpointBeforeRevision = taskFile(workers[0].cwd, id);
	const roadmapBeforeRevision = readFileSync(join(workers[0].cwd, "ROADMAP.md"), "utf8");
	const escalation = await svc.dispatch(payload("revise", { id, text: "Restrict permissions" }));
	assert.match(escalation.error, /requires additional workflow coverage/);
	assert.deepEqual(taskFile(workers[0].cwd, id), checkpointBeforeRevision);
	assert.equal(readFileSync(join(workers[0].cwd, "ROADMAP.md"), "utf8"), roadmapBeforeRevision);
	assert.equal(get().state, "running");
	assert.equal(get().version, 1);
	assert.equal(workers.length, 1);
	await send("revise", { id, text: "Only approved rows" });
	await until(() => workers.length === 2);
	ready(workers[1]);
	await until(() => get().state === "stopped");
	await send("verify", { id });
	await until(() => {
		const task = get();
		assert.notEqual(task.state, "failed", task.reason);
		return task.state === "review";
	});
	assert.match(get().diff, /candidate for task-1/);
	const stale = payload("accept", { id });
	await send("revise", { id, text: "Also omit notes" });
	assert((await svc.dispatch(stale)).error);
	assert.equal(get().version, 3);
	ready(workers[2]);
	await until(() => get().state === "stopped");
	await send("verify", { id });
	await until(() => {
		const task = get();
		assert.notEqual(task.state, "failed", task.reason);
		return task.state === "review";
	});
	const accept = payload("accept", { id });
	assert((await svc.dispatch(accept)).ok);
	assert((await svc.dispatch(accept)).ok);
	assert.equal(get().state, "done");
	assert.equal(workers.length, 4);
	assert.equal(get(32).waiting.length, 0);
	workflow(process.cwd(), "back", id, "verify", "Reopen from the CLI");
	assert.equal(svc.snapshot().manual, id);
	assert.equal(get().state, "manual");
	assert.match(get().reason, /project CLI/);
	assert((await svc.dispatch(payload("start", { ids: [ids[1]] }))).error);
	assert.equal(workers.length, 4);
});
test("parallel worktrees isolate a file conflict and serialize integration", async (t) => {
	const { workers, send, svc, get, payload } = fixture(t);
	await send("limit", { limit: 2 });
	await send("start", { ids: [ids[0], ids[1], ids[32]] });
	await until(() => get(1).state === "running");
	ready(workers[0]);
	ready(workers[1], ids[1]);
	await until(() => get(1).state === "integrate");
	assert(!existsSync("feature.txt"));
	await send("integrate", { id: ids[0] });
	await send("verify", { id: ids[0] });
	await until(() => {
		const task = get();
		assert.notEqual(task.state, "failed", task.reason);
		return task.state === "review";
	});
	assert.match((await svc.dispatch(payload("integrate", { id: ids[1] }))).error, /Finish task-1 before/);
	await send("accept", { id: ids[0] });
	await until(() => get(32).state === "running");
	assert.equal(readFileSync(join(workers[2].cwd, "feature.txt"), "utf8"), "candidate for task-1\n");
	assert((await svc.dispatch(payload("integrate", { id: ids[1] }))).error);
	assert.equal(readFileSync("feature.txt", "utf8"), "candidate for task-1\n");
	assert.equal(get(1).state, "unknown");
});
test("answer resumes the existing writer before an independent item", async (t) => {
	const { send, get, workers } = fixture(t);
	await send("start", { ids: ids.slice(0, 2) });
	workers[0].onEvent({ type: "question", text: "Which rows?" });
	workers[0].resolve({ ok: true });
	await until(() => get().state === "blocked");
	await send("answer", { id: ids[0], text: "Public rows" });
	await until(() => get().state === "running");
	assert.equal(get(1).state, "queued");
	assert.match(workers[1].prompt, /Public rows/);
});
test("a lost launch cannot become another writer after an unclean restart", async (t) => {
	const { opts, get, reopen, send, workers } = fixture(t);
	const { openWorkspace: open } = await import("../service.mjs");
	assert.throws(() => open(opts), /locked/);
	await send("start", { ids: [ids[0]] });
	await until(() => get().state === "running");
	await send("stop", { id: ids[0] });
	// Inject the durable state as if power failed between dispatch and completion.
	const { journal } = await import("../journal.mjs");
	const original = opts.directory;
	// Simulate a separate recovery journal rather than changing a live database.
	opts.directory = join(original, "recovered");
	const recovered = journal(opts.directory);
	const card = get();
	recovered.state.cards[ids[0]] = { ...card, state: "running", owned: true, original: card.title };
	recovered.save();
	recovered.close();
	await reopen();
	assert.equal(get().state, "unknown");
	assert.equal(workers.length, 1);
	await send("resolve", { id: ids[0] });
	assert.equal(get().state, "stopped");
});

test("the workspace owns one checkout and declares interface checks explicitly", async (t) => {
	const { send, root } = fixture(t);
	await send("start", { ids: [ids[0]], ui: true });
	const task = taskFile(root, ids[0]);
	assert.deepEqual(task.scope, ["ui", "web", "e2e"]);
	assert.equal(task.worktree, undefined);
});

for (const readOnly of [false, true]) {
	test("in-flight discussion preserves " + (readOnly ? "inspection" : "implementation"), async (t) => {
		const { send, get, workers, root } = fixture(t);
		const id = ids[0];
		await send("start", { ids: [id], readOnly });
		const before = get();
		await send("message", { id, text: "What is the next step?" });
		const task = get();
		const reply = task.messages.find((m) => m.kind === "reply").text;
		assert.match(reply, /What is the next step/);
		assert.match(reply, /approved brief/i);
		if (readOnly) {
			assert.match(reply, /read-only/i);
			assert.doesNotMatch(reply, /continue the implementation/i);
			assert.equal(taskFile(root, id), null);
		} else {
			assert.match(reply, /continue the implementation/i);
			assert.match(reply, /verify/);
		}
		assert.equal(task.state, "running");
		assert.equal(task.brief, before.brief);
		assert.equal(task.runs[0].id, before.runs[0].id);
		assert.equal(workers.length, 1);
	});
}

test("a detached worker cannot lose a local managed prerequisite", async (t) => {
	const { workers, get, send } = fixture(t);
	const roadmap = readFileSync("ROADMAP.md", "utf8")
		.replace("- `task-1` Goal 1\n", "")
		.replace("## Done\n", "## Done\n\n- `task-1` Goal 1\n");
	writeFileSync("ROADMAP.md", roadmap);
	execFileSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
		"-c", "commit.gpgsign=false", "commit", "-qm", "Accepted goal", "ROADMAP.md"]);
	mkdirSync(".work", { recursive: true });
	const revision = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim() + "+dirty.local";
	writeFileSync(".work/task-1.yaml", JSON.stringify({
		version: 1, change: "task-1", status: "done", worktree: { attempt: 1 }, revision,
		history: [{ action: "verify", status: "active", revision }],
	}));
	await send("limit", { limit: 2 });
	await send("start", { ids: [ids[32]] });
	assert.equal(workers.length, 0);
	assert.equal(get(32).state, "queued");
	assert.deepEqual(get(32).waiting, ["task-1"]);
});

test("Workspace persists the run measurement and exposes it in the snapshot", async (t) => {
	const { workers, send, get, reopen } = fixture(t);
	await send("start", { ids: ids.slice(0, 1), readOnly: true });
	await until(() => workers.length === 1);
	const usage = { model: "test-model", inputTokens: 5, cachedInputTokens: 0, outputTokens: 2, elapsedMs: 0 };
	workers[0].resolve({ ok: true, usage: { ...usage, private: "transcript" } });
	await until(() => get().runs[0].state === "done");
	const { waitMs } = get().runs[0].usage;
	assert.ok(Number.isSafeInteger(waitMs) && waitMs >= 0);
	await reopen();
	assert.deepEqual(get().runs[0].usage, { ...usage, waitMs, costUsd: null });
});
