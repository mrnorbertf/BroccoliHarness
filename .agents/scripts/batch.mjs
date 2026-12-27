import { randomUUID } from "node:crypto";
import { ensure, loadTask } from "./tasks.mjs";
import { roadmapDigest } from "./roadmap.mjs";
import { withWriter } from "./adaptive-runtime.mjs";

// A batch is an invocation, never an externally supplied cache or approval.
export function verifyBatch(input, run, revision) {
	const entries = JSON.parse(input);
	ensure(Array.isArray(entries) && entries.length >= 2 && entries.length <= 32, "Expected 2–32 batch entries");
	const ids = entries.map(row => row.id);
	ensure(new Set(ids).size === ids.length && ids.every(id => typeof id === "string" &&
		/^[a-z][a-z0-9-]{0,62}$/.test(id)), "Expected distinct task IDs");
	for (const { id, note } of entries) {
		const state = loadTask(id);
		ensure(!state.worktree && state.stage === "verify" && typeof note === "string" && note.trim(),
			"Integrate " + id + " into this checkout at verify before batch acceptance");
	}
	const batch = { key: randomUUID(), ids, revision: revision(), runs: new Map() };
	for (const { id, note, ds } of entries) {
		const args = ["verify", id, note, ...(ds ? ["--ds", JSON.stringify(ds)] : []), "--full"];
		try {
			withWriter(args, (args, ticket) => run(args, ticket, batch));
		} catch (error) {
			console.error(id + " blocked: " + error.message);
			process.exitCode = 1;
		}
	}
}

// A peer's recorded Now → Done edit is the only permitted drift. Require
// both an unbroken chain of roadmap hashes and identical non-roadmap bytes.
export function peerDelivery(state, verified, candidate) {
	if (!verified?.batch || verified.batch.content !== candidate) return false;
	const links = new Map();
	for (const id of state.batchIds ?? []) {
		const peer = loadTask(id);
		const last = peer.history.at(-1);
		if (peer.status === "done" && last.action === "pass" && last.stage === "deliver" &&
			last.batchMove?.key === verified.batch.key)
			links.set(last.batchMove.before, last.batchMove.after);
	}
	let hash = verified.batch.roadmap;
	const current = roadmapDigest();
	for (let i = 0; i < links.size; i++) {
		hash = links.get(hash);
		if (hash === current) return true;
	}
	return false;
}
