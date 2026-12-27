import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { ensure, loadTask, read } from "./tasks.mjs";

const file = "ROADMAP.md";
const sections = ["Now", "Next", "Later", "Ideas", "Done"];
const slug = /^[a-z][a-z0-9-]{0,62}$/;
const commit = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/;
const proof = / · (?:npm run check:ci|pnpm check:ci|focused checks) ✓ \d{4}-\d{2}-\d{2}$/;

export function fullCheckLabel() {
	return existsSync("package.json") && JSON.parse(read("package.json")).packageManager?.startsWith("npm@")
		? "npm run check:ci" : "pnpm check:ci";
}

function source() {
	ensure(lstatSync(file).isFile(), file + " must be a regular file");
	return read(file);
}

// New products may not have a Git repository yet.
export function roadmapDigest(text = source()) {
	return createHash("sha256").update(text).digest("hex");
}

// A managed task shares the planning file with other tasks in the initiating checkout.
export function verificationDigest(state, roadmap = readRoadmap()) {
	if (!state.worktree) return roadmapDigest(roadmap.text);
	const rows = new Map();
	function collect(id) {
		const item = roadmap.items.get(id);
		if (!item || rows.has(id)) return;
		rows.set(id, [id, item.section, item.title, item.after]);
		item.after.forEach(collect);
	}
	collect(state.change);
	return roadmapDigest(JSON.stringify([...rows.values()]));
}

export function readRoadmap() {
	const text = source();
	const lines = text.split(/\r?\n/);
	const items = new Map();
	let section = -1;
	for (const [index, line] of lines.entries()) {
		const where = file + ":" + (index + 1);
		if (line.startsWith("## ")) {
			ensure(line.slice(3) === sections[++section], where + " — expected order " + sections.join(", "));
			continue;
		}
		if (!line.trim() || section < 0) continue;
		const match = line.match(/^- `([^`]+)` (.+)$/);
		ensure(match && slug.test(match[1]), where + " — expected entry “- `id` Outcome”");
		const [, id, body] = match;
		ensure(!items.has(id), where + " — duplicate " + id);
		// Read the original v0.3 dependency marker in existing projects as well.
		const normalized = body.replace(/^\(\u043f\u043e\u0441\u043b\u0435/, "(after");
		const prefix = normalized.match(/^\(after ([^)]+)\) /);
		ensure(prefix || !normalized.trimStart().startsWith("(after"), where + " — invalid dependencies");
		const after = prefix ? prefix[1].split(/,\s*/) : [];
		const title = prefix ? normalized.slice(prefix[0].length) : body;
		ensure(title.trim() && after.every(s => slug.test(s)) && new Set(after).size === after.length,
			where + " — check the outcome and dependencies");
		items.set(id, { id, index, section: sections[section], title, after });
	}
	ensure(section === sections.length - 1, file + " — required sections " + sections.join(", "));

	// Reopening a prerequisite also affects work behind an already delivered step.
	const visiting = new Set();
	function ready(item) {
		if (item.waiting) return item.section === "Done" && !item.waiting.length;
		ensure(!visiting.has(item.id), file + " — dependency cycle at " + item.id);
		visiting.add(item.id);
		item.waiting = item.after.filter(id => {
			ensure(items.has(id), file + " — missing dependency " + id);
			return !ready(items.get(id));
		});
		visiting.delete(item.id);
		return item.section === "Done" && !item.waiting.length;
	}
	for (const item of items.values()) ready(item);
	return { text, lines, items };
}

function occupied(id) {
	return existsSync(`.work/${id}.yaml`);
}

function availableInHead(state) {
	const verified = state.history.findLast(event => event.action === "verify");
	if (state.status !== "done" || verified?.status !== "active" ||
		verified.revision !== state.revision || !commit.test(state.revision)) return false;
	return spawnSync("git", ["merge-base", "--is-ancestor", state.revision, "HEAD"], {
		stdio: "ignore",
	}).status === 0;
}

// The roadmap also works as plain Markdown with no local workflow history.
export function integrationBlockers(item, items, cache = new Map()) {
	if (item.waiting.length) return [];
	const visited = new Set();
	const blocked = [];
	function visit(id) {
		if (visited.has(id)) return;
		visited.add(id);
		const prerequisite = items.get(id);
		if (!cache.has(id)) {
			const state = occupied(id) ? loadTask(id) : null;
			cache.set(id, !state?.worktree || availableInHead(state));
		}
		if (!cache.get(id)) blocked.push(id);
		prerequisite.after.forEach(visit);
	}
	item.after.forEach(visit);
	return blocked;
}

function next(items, cache) {
	return [...items.values()].find(item =>
		item.section === "Next" && !item.waiting.length && !occupied(item.id) &&
		!integrationBlockers(item, items, cache).length);
}

export function showRoadmap(id) {
	// A diagnostic after a successful checkpoint write must not fail the command.
	try {
		const item = readRoadmap().items.get(id);
		console.log(".agents/skills/broccoli-roadmap/SKILL.md",
			item ? item.section + " · " + item.title : "Check the goal against ROADMAP.md");
	} catch (error) {
		console.warn(error.message);
	}
}

// Only move a single existing row. Never publish local goals or checkpoint notes.
export function transition(state, action, stage) {
	if (!["start", "pass", "back"].includes(action)) return;
	const { text, lines, items } = readRoadmap();
	const item = items.get(state.change);
	if (state.route === "research") {
		ensure(!item || action !== "start", file + " — reserve this ID for implementation and pick a separate research ID");
		return;
	}
	ensure(item || !state.roadmap, file + " — missing entry " + state.change);
	if (!item) return;
	state.roadmap = true;
	const deliver = action === "pass" && stage === "deliver";
	const reopen = action === "back" && item.section === "Done";
	ensure(reopen || item.section === "Now" || item.section === "Next",
		file + " — get approval to move " + item.id + " from " + item.section + " to Next");
	if (action === "start" || deliver || item.section === "Next")
		ensure(!item.waiting.length, file + " — first complete " + item.waiting.join(", "));
	if (action === "start") {
		const blocked = integrationBlockers(item, items);
		ensure(!blocked.length, file + " — integrate verified prerequisites into this checkout: " +
			blocked.join(", ") + ". Commit and verify any accepted local edits before integration.");
	}
	if (deliver) {
		ensure(item.section === "Now", file + " — move the item to Now and rerun verify");
		const last = state.history.findLast(e => e.action === "verify" || e.action === "back");
		ensure(last?.action === "verify" && last.status === "active", "Rerun verify");
		ensure(last.roadmapDigest === verificationDigest(state, { text, items }), file + " changed. Rerun verify");
	}
	const target = deliver ? "Done" : "Now";
	if (item.section === target) return;
	const [row] = lines.splice(item.index, 1);
	if (lines[item.index - 1] === "" && lines[item.index] === "") lines.splice(item.index, 1);
	const header = lines.indexOf("## " + target);
	const label = state.history.findLast(e => e.action === "verify")?.verification?.level === "focused"
		? "focused checks" : fullCheckLabel();
	const updated = deliver ? row + " · " + label + " ✓ " + new Date().toISOString().slice(0, 10)
		: row.replace(proof, "");
	if (lines[header + 1] !== "") lines.splice(header + 1, 0, "");
	lines.splice(header + 2, 0, updated);
	if (lines[header + 3]?.startsWith("## ") || header + 3 === lines.length)
		lines.splice(header + 3, 0, "");
	const output = lines.join(text.includes("\r\n") ? "\r\n" : "\n");
	return { text, output };
}

export function saveRoadmap({ text, output }) {
	const temp = ".work/roadmap.lock";
	writeFileSync(temp, output, { flag: "wx" });
	try {
		ensure(source() === text, file + " changed concurrently. Retry the transition");
		renameSync(temp, file);
	} finally {
		rmSync(temp, { force: true });
	}
}

function main([command = "status", ...args]) {
	ensure(!args.length && ["status", "check", "next"].includes(command), "pnpm roadmap [status|check|next]");
	const { items } = readRoadmap();
	if (command === "check") return console.log(file, "✓", items.size);
	const cache = new Map();
	if (command === "status") {
		for (const item of items.values()) {
			const { id, title, section, waiting } = item;
			let detail = waiting.length ? " · waiting for " + waiting.join(", ") : "";
			if (section === "Next" || section === "Now") {
				const blocked = integrationBlockers(item, items, cache);
				if (blocked.length) detail += " · awaiting integration of " + blocked.join(", ");
			}
			if (section === "Next" && occupied(id)) detail += " · ID taken, check workflow status";
			if (section === "Now" && occupied(id)) {
				const state = loadTask(id);
				detail += " · " + state.stage + " / " + state.status;
			}
			console.log(section, id, "—", title + detail);
		}
	}
	const item = next(items, cache);
	console.log(item ? "Next up · " + item.id + " — " + item.title : "No available goals in Next");
}

if (import.meta.main) {
	try {
		main(process.argv.slice(2));
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
