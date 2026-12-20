// Only the parent session is shared across Codex subagent events. Number chats
// locally and use the full agent ID within each chat to distinguish contexts.
export function stageExecution(stages, events) {
	const chats = new Map();
	const visits = new Map();
	const jobs = new Map();
	const assignments = new Map();
	const confirmed = new Set();
	const reported = new Set();
	for (const event of events) {
		const { agent, stage, context, attempt, role } = event;
		delete event.context;
		if (!agent) continue;
		if (typeof context === "string" && /^[a-f0-9]{16}$/.test(context)) {
			if (!chats.has(context)) chats.set(context, chats.size + 1);
			event.chat = chats.get(context);
		}
		if (!visits.has(stage)) visits.set(stage, new Map());
		const history = visits.get(stage);
		if (!history.has(attempt)) history.set(attempt, history.size + 1);
		// The lead may close work from another chat or after an upgrade.
		// Attribute the result to the original assignment, not the caller.
		const assignment = JSON.stringify([stage, attempt, agent]);
		if (!event.codex && event.action === "work") assignments.set(assignment, event.chat);
		const closing = !event.codex && ["finish", "cancel"].includes(event.action);
		const chat = closing && assignments.has(assignment) ? assignments.get(assignment) : event.chat;
		if (closing) assignments.delete(assignment);
		const identity = JSON.stringify([chat, agent]);
		const key = JSON.stringify([stage, attempt, identity]);
		let job = jobs.get(key);
		if (!job) {
			job = {
				agent, stage, chat, visit: history.get(attempt),
				current: event.current, roles: [], models: [], confirmed: false,
			};
			jobs.set(key, job);
		}
		job.at = event.at;
		if (role && !job.roles.includes(role)) job.roles.push(role);
		if (event.codex) {
			job.observed = true;
			if (event.model && !job.models.includes(event.model)) job.models.push(event.model);
			if (event.action === "spawn" && agent !== "lead") {
				job.confirmed = true;
				confirmed.add(identity);
			}
			job.tool = event.result;
			job.role ??= role;
			if (!["finish", "cancel"].includes(job.action)) job.action = event.action;
		} else {
			job.role = role;
			job.result = event.result;
			job.action = event.action;
			if (event.action !== "work") delete job.tool;
		}
		if (agent !== "lead") reported.add(identity);
	}
	const all = [...jobs.values()];
	for (const stage of stages) {
		stage.participants = all.filter(job => job.stage === stage.name);
	}
	return {
		crew: all.filter(job => job.current),
		execution: { chats: chats.size, confirmed: confirmed.size, reported: reported.size },
	};
}
