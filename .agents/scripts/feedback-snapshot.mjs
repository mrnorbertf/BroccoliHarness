import {
	closeSync, constants, fstatSync, lstatSync, mkdirSync, openSync, readFileSync,
	readdirSync, renameSync, rmSync, writeFileSync,
} from "node:fs";
import { ensure } from "./tasks.mjs";

// Only these labels may cross the checkout boundary.
export const categories = ["correction", "friction", "failure", "missing_capability", "success", "suggestion"];
export const signals = {
	"workflow.block": ["friction", "Identify the missing input and test an earlier check."],
	"workflow.back": ["friction", "Compare the return reasons and test the stage that missed the issue."],
	"workflow.reclassify": ["friction", "Replay the initial request and check the route selection."],
	"verify.failed": ["failure", "Reproduce the failing check and isolate the smallest regression case."],
	"verify.changed": ["friction", "Check which files changed during verification and isolate generated output."],
	"workflow.resume": ["success"],
	"verify.passed": ["success"],
	"workflow.done": ["success"],
};

const stages = new Set([
	"discovery", "diagnose", "requirements", "baseline", "design", "implement",
	"verify", "deliver", "collect", "compare", "findings", "other",
]);
const destination = ".work/feedback-export.json";
const imports = ".work/feedback-imports";
const maxBytes = 64 * 1024;
const stat = path => lstatSync(path, { throwIfNoEntry: false });

function directory(path, create) {
	if (!stat(path) && create) mkdirSync(path, { mode: 0o700, recursive: true });
	const entry = stat(path);
	ensure(!entry || entry.isDirectory(), "Expected a local feedback directory");
	return !!entry;
}

function fields(value, keys) {
	return value && typeof value === "object" && !Array.isArray(value) &&
		Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));
}

function validate(data) {
	const error = "Invalid feedback snapshot. Expected version 1 with aggregate counts only.";
	ensure(fields(data, ["version", "tasks", "groups"]) && data.version === 1 &&
		Array.isArray(data.groups) && Number.isSafeInteger(data.tasks) && data.tasks >= 0, error);
	const seen = new Set();
	let taskSum = 0;
	for (const row of data.groups) {
		ensure(fields(row, ["signal", "stage", "events", "tasks"]), error);
		const { signal, stage, events, tasks } = row;
		ensure(typeof signal === "string" && (
			(Object.hasOwn(signals, signal) && stages.has(stage)) ||
			(categories.some(name => signal === "note." + name) && stage === "all")
		), error);
		ensure(Number.isSafeInteger(events) && events <= 1_000_000_000 &&
			Number.isSafeInteger(tasks) && tasks > 0 && tasks <= events && tasks <= data.tasks, error);
		const key = signal + "/" + stage;
		ensure(!seen.has(key), error);
		seen.add(key);
		taskSum += tasks;
	}
	ensure(data.tasks <= taskSum, error);
	return data;
}

function readSnapshot(path) {
	let data;
	try {
		ensure(stat(path)?.isFile(), "Expected a regular file");
		const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW);
		try {
			const info = fstatSync(fd);
			ensure(info.isFile() && info.size <= maxBytes, "Invalid file");
			data = JSON.parse(readFileSync(fd, "utf8"));
		} finally {
			closeSync(fd);
		}
	} catch {
		throw new Error("Cannot read feedback snapshot. Expected a regular JSON file up to 64 KiB.");
	}
	return validate(data);
}

export function savePrivateJson(path, data) {
	const previous = stat(path);
	ensure(!previous || (previous.isFile() && previous.nlink === 1), "Expected a private feedback file");
	const tmp = path + "." + process.pid;
	const content = JSON.stringify(data, null, 2) + "\n";
	const fd = openSync(tmp, "wx", 0o600);
	try {
		try {
			writeFileSync(fd, content);
		} finally {
			closeSync(fd);
		}
		renameSync(tmp, path);
	} finally {
		rmSync(tmp, { force: true });
	}
}

export function buildSnapshot(records) {
	const groups = new Map();
	for (const entry of records) {
		const note = entry.source === "explicit";
		const signal = note ? "note." + entry.category : entry.pattern;
		const stage = note ? "all" : stages.has(entry.stage) ? entry.stage : "other";
		const key = signal + "/" + stage;
		if (!groups.has(key)) groups.set(key, { signal, stage, tasks: new Set(), events: 0 });
		const group = groups.get(key);
		group.events++;
		group.tasks.add(entry.task);
	}
	// Sorting removes information about event order. Never spread a local record into the file.
	return {
		version: 1,
		tasks: new Set(records.map(entry => entry.task)).size,
		groups: [...groups.keys()].sort().map(key => {
			const { signal, stage, events, tasks } = groups.get(key);
			return { signal, stage, events, tasks: tasks.size };
		}),
	};
}

export function exportSnapshot(records) {
	directory(".work", true);
	savePrivateJson(destination, validate(buildSnapshot(records)));
	console.log("Exported", records.length, records.length === 1 ? "event to" : "events to", destination);
}

export function slotFile(slot) {
	ensure(/^[1-9][0-9]{0,3}$/.test(slot), "Expected --slot 1 to 9999");
	directory(".work", false);
	directory(imports, false);
	return imports + "/" + slot + ".json";
}

export function storeSnapshot(data, slot) {
	const file = slotFile(slot);
	validate(data);
	directory(".work", true);
	directory(imports, true);
	savePrivateJson(file, data);
}

export function importSnapshot(path, slot) {
	storeSnapshot(readSnapshot(path), slot);
	console.log("Imported feedback into slot", slot);
}

export function importedTotals() {
	if (!directory(".work", false) || !directory(imports, false)) return;
	const grouped = new Map();
	const slots = [];
	let tasks = 0;
	let events = 0;
	for (const name of readdirSync(imports)) {
		if (!/^[1-9][0-9]{0,3}\.json$/.test(name)) continue;
		const slot = Number(name.slice(0, -5));
		let data;
		try {
			data = readSnapshot(imports + "/" + name);
		} catch {
			console.warn("Skipped invalid feedback slot", slot);
			continue;
		}
		slots.push(slot);
		tasks += data.tasks;
		for (const row of data.groups) {
			const key = row.signal + "/" + row.stage;
			if (!grouped.has(key)) grouped.set(key, { ...row, slots: 0, tasks: 0, events: 0 });
			const total = grouped.get(key);
			total.slots++;
			total.tasks += row.tasks;
			total.events += row.events;
			events += row.events;
		}
	}
	if (slots.length) return {
		tasks, events, slots: slots.sort((a, b) => a - b),
		groups: [...grouped.values()].sort((a, b) =>
			b.slots - a.slots || b.tasks - a.tasks || b.events - a.events ||
			a.signal.localeCompare(b.signal) || a.stage.localeCompare(b.stage)),
	};
}
