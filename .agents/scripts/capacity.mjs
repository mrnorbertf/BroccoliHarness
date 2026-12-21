import { taskDirectory } from "./task-worktree.mjs";
import { randomUUID } from "node:crypto";
import { lstatSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { attempt, currentCrew, ensure, loadTask, sessionKey, taskIds } from "./tasks.mjs";

const config = ".work/specialist-limit";
const file = ".work/specialist-queue.json";

function regular(path) {
	const stat = lstatSync(path, { throwIfNoEntry: false });
	ensure(!stat || (stat.isFile() && stat.nlink === 1), "Expected a regular local file at " + path);
	return Boolean(stat);
}

// SQLite releases the local file lock even on abrupt process termination.
// Never hold a project lock while running verification.
function locked(path, run) {
	for (const suffix of ["", "-journal", "-wal", "-shm"]) regular(path + suffix);
	const { DatabaseSync } = process.getBuiltinModule("node:sqlite");
	const db = new DatabaseSync(path, { timeout: 30000 });
	try {
		db.exec("BEGIN IMMEDIATE");
		return run();
	} finally { db.close(); }
}

export function pooled() {
	if (!regular(config)) return false;
	ensure(lstatSync(".work").isDirectory(), "Expected a local .work directory");
	return true;
}

export function withCapacity(args, run) {
	const [action, id] = args;
	const wait = ((action === "event" && args.length === 5) || (action === "work" && args.length === 7))
		&& args.at(-2) === "--wait" ? Number(args.splice(-2)[1]) : 0;
	ensure(Number.isSafeInteger(wait) && wait >= 0 && wait <= 3600, "Expected --wait seconds up to 3600");
	const deadline = Date.now() + wait * 1000;
	let ticket;
	const invoke = () => locked(`.work/${id}.writer.sqlite`, () =>
		["start", "event", "work", "finish", "cancel"].includes(action)
			? locked(".work/specialists.sqlite", () => run(args, ticket)) : run(args));
	for (;;) {
		try { return invoke(); }
		catch (error) {
			if (!error.ticket || Date.now() >= deadline) throw error;
			if (!ticket) console.error(error.message);
			ticket = error.ticket;
			Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, Math.min(1000, deadline - Date.now()));
		}
	}
}

function save(queue) {
	const tmp = file + "." + process.pid;
	writeFileSync(tmp, JSON.stringify(queue), { flag: "wx" });
	renameSync(tmp, file);
}

function requests() {
	return regular(file) ? JSON.parse(readFileSync(file, "utf8")) : [];
}

export function checkQueuedEvent(state, event) {
	if (!pooled()) return;
	const prior = requests().find(row => row.change === state.change && row.eventId === event.eventId &&
		row.attempt === attempt(state) && Date.now() - row.seen <= 300000);
	ensure(!prior || prior.eventDigest === event.eventDigest, "Conflicting queued event ID");
}

export function withdraw(state, agent) {
	if (!pooled()) return false;
	const queue = requests();
	const remaining = queue.filter(row => row.change !== state.change ||
		row.attempt !== attempt(state) || row.agent !== agent ||
		state.history.slice(row.offset).some(e => e.agent === agent));
	if (queue.length === remaining.length) return false;
	save(remaining);
	return true;
}

// Count only durable launches. An interrupted admission leaves at most a
// waiting request, invalidated by the corresponding checkpoint write.
export function admit(state, actor, note, revision, candidate, ticket) {
	const { agent, role, eventId, eventDigest } = actor;
	if (!pooled()) return true;
	const { change, stage } = state;
	if (state.adaptive && role === "reviewer")
		ensure(agent !== "lead" && !state.history.some(e => e.agent === agent && e.role === "implementer"),
			"Expected an independent reviewer");
	if (agent === "lead") return true;
	const pending = requests();
	if (ticket) ensure(pending.some(row => row.ticket === ticket && row.change === change &&
		row.agent === agent && row.attempt === attempt(state)), "Request withdrawn or stale. Read handoff");
	const previous = currentCrew(state).get(agent);
	if (previous?.action === "work") {
		ensure(!previous.eventId, "Assignment already active");
		ensure(previous.result === note, "Conflicting active assignment");
		return false;
	}
	const limit = Number(readFileSync(config, "utf8").trim());
	ensure(Number.isSafeInteger(limit) && limit > 0, "Expected a positive integer in " + config);
	const tasks = new Map(taskIds().map(id => [id, id === change ? state : loadTask(id)]));
	let free = limit;
	for (const task of tasks.values()) {
		if (task.status !== "active") continue;
		for (const job of currentCrew(task).values())
			if (job.action === "work" && job.agent !== "lead") free--;
	}
	const now = Date.now();
	const checked = new Map();
	const queue = pending.filter(row => {
		const task = tasks.get(row.change);
		if (task?.status !== "active" || task.stage !== row.stage || attempt(task) !== row.attempt ||
			now - row.seen > 300000 || task.history.slice(row.offset).some(e =>
				e.agent === row.agent || (row.eventId && e.eventId === row.eventId))) return false;
		if (row.change === change) return !row.eventId || row.revision === revision;
		if (!row.eventId && !task.worktree) return true;
		if (!checked.has(task)) {
			try { checked.set(task, taskDirectory(task, true)); }
			catch { checked.set(task, null); }
		}
		const directory = checked.get(task);
		if (!directory) return false;
		if (!row.eventId) return true;
		try { return row.revision === candidate(directory); }
		catch { return false; }
	});
	const index = queue.findIndex(row => row.change === change &&
		(row.agent === agent || (eventId && row.eventId === eventId)));
	ensure(!ticket || queue[index]?.ticket === ticket, "Request withdrawn or stale. Read handoff");
	if (index >= 0) {
		const row = queue[index];
		ensure(row.agent === agent && row.role === role && row.eventId === eventId &&
			row.eventDigest === eventDigest && row.noteDigest === sessionKey(note), "Conflicting queued request");
		row.seen = now;
	} else {
		queue.push({ change, stage, attempt: attempt(state), offset: state.history.length,
			agent, role, eventId, eventDigest, revision, seen: now, ticket: randomUUID(), noteDigest: sessionKey(note) });
	}
	const position = index < 0 ? queue.length : index + 1;
	if (position > free) {
		save(queue);
		const error = new Error(`Queued at position ${position}. Retry the same request within five minutes`);
		error.ticket = queue[position - 1].ticket;
		throw error;
	}
	if (pending.length) {
		if (index < 0) queue.pop();
		save(queue);
	}
	return true;
}
