// One stdio app-server per turn. Only a stored thread ID may cross turns.
import { spawn } from "node:child_process";
import { realpathSync } from "node:fs";
import { isAbsolute } from "node:path";
import { createInterface } from "node:readline";

const overrides = [
	"features.apps=false",
	"features.plugins=false",
	"features.hooks=false",
	"features.multi_agent=false",
	"features.memories=false",
	"features.skill_mcp_dependency_install=false",
	'web_search="disabled"',
	"sandbox_workspace_write.network_access=false",
	"sandbox_workspace_write.exclude_slash_tmp=true",
	"sandbox_workspace_write.exclude_tmpdir_env_var=true",
	"sandbox_workspace_write.writable_roots=[]",
	"shell_environment_policy.ignore_default_excludes=false",
];

const tokenUsageMethod = "thread/tokenUsage/updated";
const count = (value) => Number.isSafeInteger(value) && value >= 0 ? value : null;
const modelId = (value) =>
	typeof value === "string" && /^(?!sk-)[a-z0-9][a-z0-9._:-]{0,95}$/i.test(value) ? value : null;

function input(text) {
	if (typeof text !== "string" || !text.trim()) throw new Error("Expected nonempty Codex input.");
	return [{ type: "text", text, text_elements: [] }];
}

function checkPolicy(session, cwd, readOnly) {
	const policy = session.sandbox;
	if (
		session.approvalPolicy !== "never" ||
		realpathSync(session.cwd) !== cwd ||
		policy?.type !== (readOnly ? "readOnly" : "workspaceWrite") ||
		policy.networkAccess !== false ||
		(!readOnly &&
			(policy.writableRoots?.length !== 0 || !policy.excludeSlashTmp || !policy.excludeTmpdirEnvVar))
	) {
		throw new Error("Codex did not confirm the requested sandbox.");
	}
}

export async function launch({ cwd, prompt, onEvent, readOnly = false, threadId, signal }) {
	signal?.throwIfAborted();
	const initial = input(prompt);
	cwd = realpathSync(cwd);
	const grouped = process.platform !== "win32";
	// Use the desktop runtime when launched from Codex. The PATH CLI can have a
	// different model catalog. Never take an executable or a model from HTTP.
	const runtime = process.env.CODEX_APP_RUNTIME_CLI_PATH;
	const executable = runtime && isAbsolute(runtime) ? runtime : "codex";
	const env = { ...process.env };
	for (const name of [
		"CODEX_MCP_PARENT_BINDING",
		"CODEX_MCP_PARENT_PID",
		"CODEX_APP_TOOLS_PIPE_PATH",
		"CODEX_THREAD_ID",
		"CODEX_SESSION_ID",
		"CODEX_TOOL_CALL_ID",
	])
		delete env[name];
	const child = spawn(executable, ["app-server", "--stdio", ...overrides.flatMap((x) => ["-c", x])], {
		cwd,
		env,
		detached: grouped,
		stdio: ["pipe", "pipe", "ignore"],
	});
	const pending = new Map();
	const { promise: done, resolve: complete } = Promise.withResolvers();
	let sequence = 0,
		turnId,
		result,
		stopping,
		force,
		deadline,
		runTimer;
	const early = [];
	const freshThread = !threadId;
	const usage = {
		model: null,
		inputTokens: null,
		cachedInputTokens: null,
		outputTokens: null,
		elapsedMs: null,
	};

	function kill() {
		try {
			if (grouped && child.pid) process.kill(-child.pid, "SIGKILL");
			else child.kill("SIGKILL");
		} catch (error) {
			if (error.code !== "ESRCH") onEvent({ type: "error", text: "Unable to confirm Codex stopped." });
		}
	}
	function finish(error) {
		if (result) return;
		result = error ? { ok: false, error, usage } : { ok: true, usage };
		clearTimeout(runTimer);
		clearTimeout(deadline);
		signal?.removeEventListener("abort", abort);
		for (const request of pending.values()) request.reject(new Error(error || "Codex turn ended."));
		pending.clear();
		child.stdin.end();
		force = setTimeout(kill, 3000);
		if (error) onEvent({ type: "error", text: error });
	}
	child.once("close", () => {
		if (!result) finish("Codex disconnected before confirming the result.");
		clearTimeout(force);
		complete(result);
	});
	child.on("error", () => finish("Unable to start Codex. Check the CLI installation and sign-in."));
	child.stdin.on("error", () => finish("Codex input stream closed."));
	child.stdout.on("error", () => finish("Codex output stream closed."));
	function write(frame) {
		child.stdin.write(JSON.stringify(frame) + "\n");
	}
	function rpc(method, params) {
		if (result) return Promise.reject(new Error("Codex turn ended."));
		const id = ++sequence;
		const request = Promise.withResolvers();
		pending.set(id, { ...request, method });
		const timer = setTimeout(() => {
			pending.delete(id);
			request.reject(new Error(`Codex ${method} timed out. Delivery unknown.`));
		}, 30000);
		write({ id, method, params });
		return request.promise.finally(() => clearTimeout(timer));
	}
	function notify(method, params) {
		if (params?.threadId !== threadId) return;
		if (method === "turn/completed" && params.turn?.id === turnId) {
			const status = params.turn.status;
			usage.elapsedMs = count(params.turn.durationMs);
			if (stopping || status === "interrupted") finish("Codex turn interrupted.");
			else if (status === "completed") finish();
			else
				finish("Codex turn failed. Check sign-in, model availability, connectivity and usage limits.");
		} else if (method === tokenUsageMethod && freshThread && params.turnId === turnId) {
			// A fresh thread has no earlier turns. Each update replaces its cumulative snapshot.
			const total = params.tokenUsage?.total;
			usage.inputTokens = count(total?.inputTokens);
			usage.cachedInputTokens = count(total?.cachedInputTokens);
			if (usage.inputTokens !== null && usage.cachedInputTokens > usage.inputTokens)
				usage.cachedInputTokens = null;
			usage.outputTokens = count(total?.outputTokens);
		} else if (method === "item/completed" && params.turnId === turnId) {
			const item = params.item;
			if (item?.type !== "agentMessage") return;
			if (item.text)
				onEvent({ type: item.phase === "commentary" ? "progress" : "reply", text: item.text });
			for (const question of item.questions || []) onEvent({ type: "question", text: question.title });
		}
	}
	const lines = createInterface({ input: child.stdout });
	lines.on("line", (line) => {
		if (result) return;
		try {
			const { id, method, params, error, result: response } = JSON.parse(line);
			if (method && id !== undefined) {
				// Never grant extra permissions, execute dynamic tools or provide credentials.
				if (method === "item/tool/requestUserInput" && params.threadId === threadId) {
					for (const q of params.questions) onEvent({ type: "question", text: q.question });
				}
				write({ id, error: { code: -32601, message: "Interactive requests unavailable." } });
			} else if (method) {
				if (method !== "turn/completed" && method !== "item/completed" && method !== tokenUsageMethod)
					return;
				if (!turnId) early.push([method, params]);
				else notify(method, params);
			} else {
				const request = pending.get(id);
				if (!request) return;
				pending.delete(id);
				if (error)
					request.reject(new Error(`Codex rejected ${request.method} (${Number(error.code)}).`));
				else request.resolve(response);
			}
		} catch {
			finish("Invalid Codex app-server response.");
		}
	});
	async function stop() {
		if (!result && !stopping) {
			stopping = true;
			deadline = setTimeout(() => finish("Codex interrupt timed out."), 5000);
			rpc("turn/interrupt", { threadId, turnId }).catch(() => finish("Codex interrupt failed."));
		}
		await done;
	}
	function abort() {
		if (turnId) void stop();
		else finish("Codex startup cancelled.");
	}
	signal?.addEventListener("abort", abort, { once: true });
	try {
		await rpc("initialize", { clientInfo: { name: "broccoli_workspace", version: "1.0.0" } });
		write({ method: "initialized" });
		// Codex merges config tables. An empty mcp_servers table would retain user entries.
		const { config } = await rpc("config/read", { cwd });
		const servers = Object.keys(config.mcp_servers ?? {});
		const session = await rpc(threadId ? "thread/resume" : "thread/start", {
			threadId,
			cwd,
			model: env.BROCCOLI_CODEX_MODEL || undefined,
			approvalPolicy: "never",
			sandbox: readOnly ? "read-only" : "workspace-write",
			config: { mcp_servers: Object.fromEntries(servers.map((key) => [key, { enabled: false }])) },
		});
		checkPolicy(session, cwd, readOnly);
		if (!session.thread?.id || (threadId && session.thread.id !== threadId))
			throw new Error("Unexpected Codex thread.");
		threadId = session.thread.id;
		usage.model = modelId(session.model);
		const { turn } = await rpc("turn/start", {
			threadId,
			input: initial,
			approvalPolicy: "never",
			sandboxPolicy: session.sandbox,
		});
		if (!turn?.id) throw new Error("Missing Codex turn ID.");
		turnId = turn.id;
		runTimer = setTimeout(() => void stop(), 30 * 60 * 1000);
		for (const [method, params] of early.splice(0)) if (!result) notify(method, params);
		async function send(text) {
			if (stopping || result) throw new Error("No active Codex turn.");
			const response = await rpc("turn/steer", {
				threadId,
				expectedTurnId: turnId,
				input: input(text),
			});
			if (response.turnId !== turnId) throw new Error("Codex returned a different turn ID.");
		}
		return { send, stop, done, threadId, pid: child.pid };
	} catch (error) {
		finish(error.message);
		await done;
		throw error;
	}
}
