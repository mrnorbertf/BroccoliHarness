// Observations only. Do not store prompts, tool arguments, responses or transcripts.
import { appendFileSync, constants, readFileSync } from "node:fs";

async function record(input) {
	const { session_id, hook_event_name, agent_id, agent_type, tool_name } =
		input;
	if (!session_id) return;
	const { agentId, attempt, contextKey, modelSlug, loadTask, sessionKey, taskIds } =
		await import("./tasks.mjs");
	const session = sessionKey(session_id);
	const tasks = [];
	for (const id of taskIds()) {
		try {
			const task = loadTask(id);
			if (task.session === session && task.status === "active")
				tasks.push(task);
		} catch {
			/* Ignore unrelated broken checkpoints. */
		}
	}
	if (tasks.length !== 1) return;
	const [task] = tasks;
	if ((hook_event_name === "SubagentStart" || hook_event_name === "SubagentStop") &&
		(!agent_id || agent_id === "lead")) return;
	const agent = agent_id || "lead";
	if (typeof agent !== "string" || !agentId.test(agent)) return;
	const role = agent_type?.replace(/^broccoli_/, "");
	const tools = {
		Bash: "Terminal command",
		apply_patch: "Edit files",
		spawn_agent: "Start subagent",
		wait_agent: "Wait for subagent",
	};
	const tool = Object.hasOwn(tools, tool_name)
		? tools[tool_name]
		: tool_name?.startsWith("mcp__")
			? "Call MCP"
			: "Tool call";
	const actions = {
		SubagentStart: ["spawn", "Subagent started"],
		SubagentStop: ["stop", "Subagent turn ended"],
		PreToolUse: ["tool", tool],
		PostToolUse: ["return", tool + " · call completed"],
		Interrupt: ["interrupt", "Execution interrupted"],
		Stop: ["stop", "Turn ended"],
	};
	if (!Object.hasOwn(actions, hook_event_name)) return;
	const [action, result] = actions[hook_event_name];
	const event = {
		at: new Date().toISOString(),
		agent,
		stage: task.stage,
		attempt: attempt(task),
		context: contextKey(task.change, session),
		model: modelSlug(input.model),
		role: role && /^[a-z_]{1,40}$/.test(role) ? role : undefined,
		action,
		result,
	};
	appendFileSync(`.work/${task.change}.events`, JSON.stringify(event) + "\n", {
		flag:
			constants.O_WRONLY |
			constants.O_CREAT |
			constants.O_APPEND |
			constants.O_NOFOLLOW,
		mode: 0o600,
	});
}

try {
	await record(JSON.parse(readFileSync(0, "utf8")));
} catch {
	/* Telemetry must never block an agent. */
}
console.log("{}");
