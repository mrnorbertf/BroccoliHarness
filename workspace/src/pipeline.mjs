// Presentation only. Dispatch still validates the current checkout and revision.
const names = {
	backlog: "Backlog",
	waiting: "Waiting on dependencies",
	manual: "Managed in CLI",
	manualBlocked: "Blocked in CLI",
	queued: "Queued",
	running: "Agent working",
	review: "Ready for review",
	failed: "Run failed",
	stopped: "Stopped",
	blocked: "Needs an answer",
	done: "Done",
	unknown: "Check previous run",
	verifying: "Verifying",
	starting: "Starting",
	canceling: "Stopping",
	integrate: "Ready to integrate",
	applying: "Applying changes",
	accepting: "Accepting",
};

export const attention = (t) =>
	["manualBlocked", "failed", "blocked", "review", "unknown", "integrate", "stopped"].includes(t.state);

function phase(task, flow) {
	if (task.readOnly || !flow.tracked) return null;
	if (task.state === "done") return "Done";
	if (["review", "accepting"].includes(task.state)) return "Review";
	if (flow.ready || flow.checkFailed || task.state === "verifying") return "Verify";
	if (task.state === "integrate") return "Integrate";
	if (task.state === "unknown" || task.state === "applying") return null;
	return "Agent";
}

// Use a short opening sentence as the heading when a roadmap row also contains acceptance criteria.
export function taskTitle(task) {
	const text = task.brief || task.title;
	const prefix = text.match(/^(P[0-3])\s+·\s+(?=\S)/u);
	const priority = prefix?.[1];
	const body = prefix ? text.slice(prefix[0].length) : text;
	const opening = body.match(/^([^.!?\n]{12,94})[.!?]\s+([\s\S]+)$/u);
	if (body.length > 105 && opening) return { heading: opening[1], rest: opening[2], priority };
	return body.length > 105 ? { heading: task.id, rest: body, priority } : { heading: body, priority };
}

export function pipeline(snapshot) {
	const { tasks, project } = snapshot;
	const owner = tasks.find(
		(t) =>
			t.checkout === project &&
			!t.readOnly &&
			t.stage &&
			!["backlog", "done", "waiting"].includes(t.state),
	);
	return tasks.map((task) => {
		const { state, stage, checkout, runs } = task;
		const local = checkout === project && !task.readOnly;
		const ready = state === "stopped" && local && stage === "verify";
		const last = task.events?.at(-1);
		const checkFailed =
			state === "failed" &&
			local &&
			stage === "verify" &&
			last?.action === "verify" &&
			last.stage === "verify";
		const blockedBy = state === "integrate" && owner && owner.id !== task.id ? owner.id : null;
		const tracked =
			state === "done"
				? runs.length > 0
				: !["backlog", "waiting", "manual", "manualBlocked"].includes(state);
		const title = blockedBy
			? "Waiting to integrate"
			: ready
				? "Ready to verify"
				: checkFailed
					? "Verification failed"
					: names[state] || state;
		const group =
			state === "done"
				? "Completed"
				: blockedBy || (state === "queued" && task.waiting.length)
					? "Waiting"
					: attention(task)
						? "Needs attention"
						: tracked || state === "manual"
							? "In progress"
							: "Backlog";
		const flow = { title, ready, checkFailed, blockedBy, tracked, group };
		flow.phase = phase(task, flow);
		return { ...task, flow };
	});
}

// The CLI can include installation warnings, command prefixes and a workflow footer.
// Prefer direct diagnostics. Preserve the complete received output separately.
export function failureSummary(text) {
	const lines = (text || "")
		.split("\n")
		.map((line) => line.trim())
		.filter(Boolean);
	const format = text?.match(/Code style issues found in (\d+ files?)/i);
	if (format) return "Formatting issues in " + format[1] + ".";
	const error = lines.find((line) => /^(?:error\b|fail(?:ed)?\b|✖|×)|\berror TS\d+:/i.test(line));
	const summary = error || (lines.length === 1 && lines[0]) || "Open the output below for details.";
	return summary.length > 180 ? summary.slice(0, 179) + "…" : summary;
}
