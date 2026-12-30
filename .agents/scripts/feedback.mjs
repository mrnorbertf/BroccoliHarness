import { promote } from "./guidance.mjs";
import { closeSync, constants, fstatSync, lstatSync, openSync, readFileSync, readSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { categories, exportSnapshot, importedTotals, importSnapshot, signals } from "./feedback-snapshot.mjs";
import { ensure, loadTask, read } from "./tasks.mjs";

const file = ".work/feedback.jsonl";
const failureHints = {
	"verify.preflight": "Check the reported prerequisite. Run pnpm preflight for tools or inspect temporary space and missing fixtures for candidate failures.",
	"verify.isolation": "Review worktree setup, dependency installation or cleanup before retrying.",
};
const taskId = /^[a-z][a-z0-9-]{0,62}$/;
const patternId = /^[a-z][a-z0-9._-]{0,79}$/;
export const feedbackUsage = [
	'pnpm feedback promote SCOPE skill|guide|reference "Lesson" --reviewed FILE#LNUMBER',
	"pnpm feedback report | review | export | import FILE --slot N",
	'pnpm feedback add TASK CATEGORY PATTERN "Observation" [--cause "Cause" --proposal "Proposal"]',
].join("\n");
const lessonActions = new Set(["block", "back", "reclassify"]);

function checkStorage(root = ".") {
	const dir = lstatSync(join(root, ".work"), { throwIfNoEntry: false });
	ensure(!dir || dir.isDirectory(), "Expected a local .work directory");
	const log = lstatSync(join(root, file), { throwIfNoEntry: false });
	ensure(!log || (log.isFile() && log.nlink === 1), "Expected a private regular feedback file");
	return log;
}

function append(state, event) {
	checkStorage();
	const version = lstatSync(".agents/VERSION", { throwIfNoEntry: false })?.isFile()
		? read(".agents/VERSION").trim()
		: JSON.parse(read("package.json")).version;
	ensure(typeof version === "string" && /^[0-9][a-zA-Z0-9.+-]{0,63}$/.test(version), "Invalid harness version");
	const record = { task: state.change, version, ...event };
	const fd = openSync(file, constants.O_RDWR | constants.O_CREAT | constants.O_APPEND | constants.O_NOFOLLOW, 0o600);
	try {
		// Separate a partial last line from the next event after an interrupted write.
		const { size } = fstatSync(fd);
		const last = Buffer.alloc(1);
		if (size) readSync(fd, last, 0, 1, size - 1);
		const separator = size && last[0] !== 10 ? "\n" : "";
		writeFileSync(fd, separator + JSON.stringify(record) + "\n");
	} finally {
		closeSync(fd);
	}
}

// Called only after the checkpoint has been committed. Never copy free-form notes.
export function recordFeedback(state, verification) {
	const { action, at, stage, status } = state.history.at(-1);
	// Keep the original pattern vocabulary for older collectors reading raw journals.
	const failure = Object.hasOwn(failureHints, verification) ? verification : undefined;
	const pattern = failure ? "verify.failed" : verification ?? (status === "done" ? "workflow.done" : "workflow." + action);
	if (!Object.hasOwn(signals, pattern)) return;
	try {
		append(state, {
			at, stage, source: "workflow", category: signals[pattern][0], pattern, failure,
			step: state.history.length,
			target: action === "back" ? state.stage : undefined,
		});
	} catch {
		console.warn("Checkpoint saved. Could not append feedback to " + file);
	}
	const relevant = lessonActions.has(action) || (action === "verify" && status === "blocked");
	const recovered = status === "done" && state.history.some(event =>
		lessonActions.has(event.action) || (event.action === "verify" && event.status === "blocked"));
	if (relevant || recovered) {
		console.log("If this revealed a reusable lesson, record the observation, known cause and proposed improvement.");
		console.log(`  pnpm feedback add ${state.change} CATEGORY PATTERN "Observation" --cause "Cause" --proposal "Proposal"`);
	}
}

function validSummary(value) {
	return typeof value === "string" && value.trim().length > 0 &&
		value.length <= 240 && !/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u.test(value);
}

function add([task, category, pattern, summary, ...options]) {
	ensure(taskId.test(task), "Expected a task slug");
	ensure(categories.includes(category), "Categories: " + categories.join(", "));
	ensure(patternId.test(pattern), "Use a short lowercase pattern key");
	ensure(validSummary(summary), "Use a single line of up to 240 characters");
	let details = {};
	if (options.length) {
		const [first, firstValue, second, secondValue] = options;
		ensure(options.length === 4 &&
			((first === "--cause" && second === "--proposal") ||
				(first === "--proposal" && second === "--cause")),
			"Supply --cause and --proposal together, once each");
		ensure(validSummary(firstValue) && validSummary(secondValue),
			"Use a single line of up to 240 characters for each cause and proposal");
		details = {
			cause: (first === "--cause" ? firstValue : secondValue).trim(),
			proposal: (first === "--proposal" ? firstValue : secondValue).trim(),
		};
	}
	checkStorage();
	let state;
	try {
		state = loadTask(task);
	} catch {
		throw new Error("Expected an existing, readable workflow task");
	}
	ensure(typeof state.stage === "string" && /^[a-z]+$/.test(state.stage), "Invalid task stage");
	append(state, {
		at: new Date().toISOString(), stage: state.stage, source: "explicit",
		category, pattern, observation: summary.trim(), ...details,
	});
	console.log("Recorded", category, pattern, "for", task);
}

function valid(event) {
	if (typeof event?.task !== "string" || !taskId.test(event.task)) return false;
	if (typeof event.stage !== "string" || !/^[a-z]+$/.test(event.stage)) return false;
	if (typeof event.pattern !== "string" || !patternId.test(event.pattern)) return false;
	if (typeof event.at !== "string" || !Number.isFinite(Date.parse(event.at))) return false;
	if (event.source === "explicit") {
		const legacy = event.cause === undefined && event.proposal === undefined;
		return categories.includes(event.category) && validSummary(event.observation) &&
			(legacy || (validSummary(event.cause) && validSummary(event.proposal)));
	}
	return event.source === "workflow" && Object.hasOwn(signals, event.pattern) &&
		event.category === signals[event.pattern][0] &&
		(event.target === undefined || (typeof event.target === "string" && /^[a-z]+$/.test(event.target)));
}

function parseEvents(content, strict) {
	const rows = new Map();
	let skipped = 0;
	let synthetic = 0;
	for (const line of content.split("\n")) {
		if (!line.trim()) continue;
		try {
			const event = JSON.parse(line);
			if (event?.source === "synthetic") {
				synthetic++;
				continue;
			}
			if (!valid(event)) {
				skipped++;
				continue;
			}
			const key = [event.source, event.task, event.at, event.step, event.stage, event.target,
				event.pattern, event.failure, event.category, event.observation, event.cause, event.proposal];
			rows.set(JSON.stringify(key), event);
		} catch {
			skipped++;
		}
	}
	if (strict) {
		ensure(!skipped, "Incomplete or invalid feedback journal");
		return [...rows.values()];
	}
	if (skipped) console.warn("Skipped invalid feedback records:", skipped);
	if (synthetic) console.log("Synthetic observations excluded:", synthetic);
	return [...rows.values()];
}

function events() {
	return checkStorage() ? parseEvents(read(file), false) : [];
}

// Collection must not replace a good snapshot with a partial or missing journal.
export function projectEvents(root) {
	if (!checkStorage(root)) return;
	const fd = openSync(join(root, file), constants.O_RDONLY | constants.O_NOFOLLOW);
	try {
		const log = fstatSync(fd);
		ensure(log.isFile() && log.nlink === 1, "Expected a private feedback file");
		return parseEvents(readFileSync(fd, "utf8"), true);
	} finally {
		closeSync(fd);
	}
}

function counts(events, tasks) {
	return `${events} event${events === 1 ? "" : "s"} · ${tasks} task${tasks === 1 ? "" : "s"}`;
}

function showLocal(review) {
	const records = events();
	if (!records.length) return console.log("No local workflow feedback yet.");
	const groups = new Map();
	for (const entry of records) {
		const { source, category, stage, target, task } = entry;
		const pattern = source === "workflow" && entry.pattern === "verify.failed" && Object.hasOwn(failureHints, entry.failure)
			? entry.failure : entry.pattern;
		const path = source === "workflow" ? stage + (target ? " → " + target : "") : "explicit";
		const key = [category, pattern, path].join(" · ");
		if (!groups.has(key)) groups.set(key, { key, tasks: new Set(), entries: [] });
		const group = groups.get(key);
		group.tasks.add(task);
		group.entries.push(entry);
	}
	console.log(review ? "Feedback review" : "Feedback report", "·",
		counts(records.length, new Set(records.map(e => e.task)).size));
	const ranked = [...groups.values()].sort((a, b) =>
		b.tasks.size - a.tasks.size || b.entries.length - a.entries.length || a.key.localeCompare(b.key));
	let candidates = 0;
	for (const { key, tasks, entries } of ranked) {
		const first = entries[0];
		if (review && first.source === "workflow" && first.category === "success") continue;
		const total = counts(entries.length, tasks.size);
		if (!review) {
			console.log(total, "·", key);
			continue;
		}
		candidates++;
		console.log("\n" + (tasks.size > 1 ? "Recurring" : "Single task"), "·", key, "·", total);
		console.log("  Tasks:", [...tasks].join(", "));
		if (first.source === "workflow") console.log(" ", Object.hasOwn(failureHints, first.failure) ? failureHints[first.failure] : signals[first.pattern][1]);
		else {
			for (const entry of entries) {
				console.log(" ", entry.task, "·", entry.stage, "·", entry.observation);
				if (entry.cause !== undefined) {
					console.log("    Cause ·", entry.cause);
					console.log("    Proposal ·", entry.proposal);
				}
			}
			console.log("  Reproduce a representative case and check a control before changing guidance.");
		}
	}
	if (review && !candidates) console.log("No review candidates.");
}

export function showImported(review) {
	const totals = importedTotals();
	if (!totals) return;
	console.log("\nImported feedback ·", counts(totals.events, totals.tasks));
	console.log("Slots:", totals.slots.join(", "));
	let shown = 0;
	for (const { signal, stage, events, tasks, slots } of totals.groups) {
		const advice = signals[signal]?.[1];
		if (review && !advice && !signal.startsWith("note.")) continue;
		console.log(counts(events, tasks), "·", slots, slots === 1 ? "slot" : "slots", "·", signal, "·", stage);
		if (review) console.log(" ", advice ?? "Request a sanitized example before generalizing from category totals.");
		shown++;
	}
	if (review && !shown) console.log("No imported review candidates.");
}

export function runFeedback([command, ...args]) {
	if (command === "--help" && !args.length) console.log(feedbackUsage);
	else if (command === "promote") promote(args);
	else if (command === "add" && args.length >= 4) add(args);
	else if (!args.length && command === "export") exportSnapshot(events());
	else if (command === "import" && args.length === 3 && args[1] === "--slot")
		importSnapshot(args[0], args[2]);
	else if (!args.length && ["report", "review"].includes(command)) {
		showLocal(command === "review");
		showImported(command === "review");
	} else throw new Error(feedbackUsage);
}

if (import.meta.main) {
	try {
		runFeedback(process.argv.slice(2));
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
