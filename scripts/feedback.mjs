// Harness-only connections. Never load code or start a process in a project.
import { lstatSync, mkdirSync, realpathSync, renameSync, unlinkSync, writeFileSync } from "node:fs";
import { isAbsolute, join } from "node:path";
import { projectEvents, runFeedback, showImported } from "../.agents/scripts/feedback.mjs";
import { buildSnapshot, savePrivateJson, slotFile, storeSnapshot } from "../.agents/scripts/feedback-snapshot.mjs";
import { ensure, read } from "../.agents/scripts/tasks.mjs";

const registry = ".work/feedback-projects.json";
const lock = ".work/feedback-projects.lock";
const stat = path => lstatSync(path, { throwIfNoEntry: false });
const canonical = realpathSync.native;
const usage = "pnpm feedback connect PATH [--slot N] | list | disconnect N | collect";

function projects() {
	const file = stat(registry);
	if (!file) return {};
	try {
		ensure(file.isFile() && file.nlink === 1);
		const slots = JSON.parse(read(registry));
		ensure(slots && typeof slots === "object" && !Array.isArray(slots));
		const roots = new Set();
		for (const [slot, path] of Object.entries(slots)) {
			ensure(/^[1-9][0-9]{0,3}$/.test(slot) && typeof path === "string" &&
				isAbsolute(path) && !roots.has(path));
			roots.add(path);
		}
		return slots;
	} catch {
		throw new Error("Check the private feedback project registry before continuing.");
	}
}

function connect(slots, path, requested) {
	let root;
	try {
		root = canonical(path);
		ensure(stat(root)?.isDirectory() && root !== canonical("."));
		const work = stat(join(root, ".work"));
		ensure(!work || work.isDirectory());
		const log = stat(join(root, ".work/feedback.jsonl"));
		ensure(log ? log.isFile() && log.nlink === 1 : stat(join(root, ".agents/VERSION"))?.isFile());
	} catch {
		throw new Error("Expected another local project with a Broccoli version marker or a regular feedback journal.");
	}
	const existing = Object.keys(slots).find(slot => slots[slot] === root);
	if (existing) {
		ensure(requested === undefined || existing === requested, "Project already connected in slot " + existing);
		return console.log("Already connected in slot", existing);
	}
	let slot = requested;
	if (slot === undefined) {
		let next = 1;
		while (next <= 9999 && (slots[next] || stat(slotFile(next)))) next++;
		ensure(next <= 9999, "No free feedback slot");
		slot = String(next);
	}
	const previous = stat(slotFile(slot));
	ensure(!slots[slot], "Slot already connected");
	ensure(!previous || (previous.isFile() && previous.nlink === 1), "Unsafe feedback slot");
	slots[slot] = root;
	savePrivateJson(registry, slots);
	console.log("Connected slot", slot);
}

function disconnect(slots, slot) {
	const snapshot = slotFile(slot);
	ensure(Object.hasOwn(slots, slot), "No connection in that slot");
	const previous = stat(snapshot);
	const pending = snapshot + ".disconnect";
	if (previous) {
		ensure(previous.isFile() && previous.nlink === 1 && !stat(pending), "Unsafe feedback slot");
		renameSync(snapshot, pending);
	}
	delete slots[slot];
	try {
		savePrivateJson(registry, slots);
	} catch (error) {
		if (previous) renameSync(pending, snapshot);
		throw error;
	}
	if (previous) unlinkSync(pending);
	console.log("Disconnected slot", slot);
}

function collect(slots) {
	let updated = 0, waiting = 0, failed = 0;
	for (const [slot, root] of Object.entries(slots)) {
		let reason = "project unavailable or redirected";
		try {
			ensure(canonical(root) === root && root !== canonical(".") && stat(root)?.isDirectory());
			reason = "unreadable or invalid journal";
			const records = projectEvents(root);
			if (!records?.length) {
				reason = "missing or empty journal";
				ensure(!stat(slotFile(slot)) && stat(join(root, ".agents/VERSION"))?.isFile());
				console.log("Slot", slot, "· waiting for the first event");
				waiting++;
				continue;
			}
			reason = "could not save snapshot";
			storeSnapshot(buildSnapshot(records), slot);
			console.log("Slot", slot, "· updated");
			updated++;
		} catch {
			console.error("Slot", slot, "·", reason, "· previous counts unchanged");
			failed++;
		}
	}
	console.log("Updated", updated, "· waiting", waiting, "· failed", failed);
	if (failed) process.exitCode = 1;
	showImported(false);
}

function main([command, ...args]) {
	if (!command || command === "--help") {
		console.log(usage);
		console.log('pnpm feedback report | review | export | import FILE --slot N | add TASK CATEGORY PATTERN "Summary"');
		return;
	}
	if (!["connect", "list", "disconnect", "collect", "import"].includes(command))
		return runFeedback([command, ...args]);
	const work = stat(".work");
	ensure(!work || work.isDirectory(), "Expected a local .work directory");
	if (command === "list") {
		ensure(!args.length, usage);
		const entries = Object.entries(projects());
		for (const [slot, path] of entries) console.log("Slot", slot, "·", JSON.stringify(path));
		if (!entries.length) console.log("No connected projects. Run pnpm feedback connect PATH.");
		return;
	}
	if (!work) mkdirSync(".work", { mode: 0o700, recursive: true });
	try {
		writeFileSync(lock, String(process.pid), { flag: "wx", mode: 0o600 });
	} catch {
		throw new Error("Feedback registry busy or unwritable. Check " + lock);
	}
	try {
		const slots = projects();
		if (command === "connect" && (args.length === 1 || (args.length === 3 && args[1] === "--slot")))
			return connect(slots, args[0], args[2]);
		if (command === "disconnect" && args.length === 1) return disconnect(slots, args[0]);
		if (command === "collect" && !args.length) {
			if (!Object.keys(slots).length) return console.log("No connected projects. Run pnpm feedback connect PATH.");
			return collect(slots);
		}
		if (command === "import") {
			ensure(!Object.hasOwn(slots, args[2]), "Slot managed by feedback collect");
			return runFeedback([command, ...args]);
		}
		throw new Error(usage);
	} finally {
		unlinkSync(lock);
	}
}

try {
	main(process.argv.slice(2));
} catch (error) {
	console.error(error.message);
	process.exitCode = 1;
}
