import { createHash } from "node:crypto";
import { lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";

// Delivery, integration, planning and reports consult the same checkpoint.
// Ignore assignment notes, but never let a retry inherit an earlier pass.
export function acceptanceIssue(state, revision = state.revision, delivered = true) {
	const { history } = state;
	if (!revision || (delivered && (state.status !== "done" || state.revision !== revision)))
		return "Workflow has not delivered this revision";
	const index = history.findLastIndex(e => e.action === "verify");
	const verified = history[index];
	if (index < 0 || verified.stage !== "verify" || verified.revision !== revision)
		return "Missing or stale verification";
	const tail = history.slice(index + 1);
	if (tail.some(e => ["back", "resume", "block", "replan", "reclassify"].includes(e.action)))
		return "Verification was superseded";
	if (delivered && !tail.some(e => e.action === "pass" && e.stage === "deliver" &&
		e.revision === revision && e.status === "done")) return "Missing delivery";
	for (const run of [verified, ...tail.filter(e => e.action === "integration")]) {
		const checks = run.verification;
		if (run.application && (run.application.status !== "passed" || run.application.recovery?.failed !== 0))
			return "Missing application acceptance or failed recovery";
		if (run.revision !== revision || run.status !== "active" ||
			!["focused", "full"].includes(checks?.level) || !Array.isArray(checks.steps) ||
			!checks.steps.some(step => step.name && step.name !== "Preflight") ||
			checks.steps.some(step => !["passed", "reused"].includes(step.status)))
			return "Failed, incomplete or stale " + run.action;
		if (run.scenarios?.some(row => !["passed", "reused"].includes(row.status)) ||
			state.scenarios?.some(name => !run.scenarios?.some(row => row.name === name &&
				["passed", "reused"].includes(row.status) && row.test)))
			return "Missing passing scenario evidence";
	}
	if (state.scope?.includes("ui") && (!verified.ds || !(verified.screenshots?.length >= 2)))
		return "Missing visual review";
}

const snapshot = ".work/legacy-acceptance.json";
const hash = text => createHash("sha256").update(text).digest("hex");
const stat = file => lstatSync(file, { throwIfNoEntry: false });
function read(file) {
	if (!stat(file)?.isFile()) throw new Error("Expected regular file: " + file);
	return readFileSync(file, "utf8");
}

function rows(root) {
	const dir = join(root, ".broccoli");
	if (stat(dir) && !stat(dir).isDirectory()) throw new Error("Unsafe installation directory");
	const config = join(dir, "install.json");
	const path = stat(config) ? JSON.parse(read(config)).roadmap : "ROADMAP.md";
	if (!["ROADMAP.md", ".broccoli/ROADMAP.md"].includes(path)) throw new Error("Invalid roadmap path");
	const file = join(root, path);
	const result = new Map();
	let section = "";
	if (stat(file)) for (const line of read(file).split(/\r?\n/)) {
		if (line.startsWith("## ")) section = line;
		const id = line.match(/^- `([a-z][a-z0-9-]*)` /)?.[1];
		if (id) result.set(id, hash(section + "\n" + line));
	}
	return result;
}

// Pin only the exact pre-upgrade checkpoint and its original planning row.
// No evidence is created and no delivery, dependency or cleanup is authorized.
export function legacyBytes(root) {
	const dir = join(root, ".work");
	const entries = [];
	if (stat(dir)) {
		if (!stat(dir).isDirectory()) throw new Error("Unsafe workflow directory");
		const files = readdirSync(dir).sort();
		if (files.some(file => file.endsWith(".writer"))) throw new Error("Busy workflow writer");
		const plan = rows(root);
		for (const file of files.filter(file => /^[a-z][a-z0-9-]{0,62}\.yaml$/.test(file))) {
			const id = file.slice(0,-5);
			const text = read(join(dir,file));
			const task = parse(text, { maxAliasCount: 50 });
			if (task?.version !== 1 || task.change !== id || !Array.isArray(task.history))
				throw new Error("Invalid checkpoint: " + id);
			if (task.acceptanceVersion || (task.route === "research" && task.status === "done" && !plan.has(id))) continue;
			const reason = task.status === "done" ? acceptanceIssue(task) :
				task.status === "blocked" ? "Blocked before upgrade" : "In progress before upgrade";
			if (reason) entries.push({ id, status: task.status, reason, checkpoint: hash(text), row: plan.get(id) });
		}
	}
	return JSON.stringify({version:1,entries}, null, 2) + "\n";
}

export function captureLegacy(root = process.cwd()) {
	const file = join(root,snapshot);
	if (stat(file)) throw new Error("Legacy history already captured");
	const bytes = legacyBytes(root);
	mkdirSync(join(root,".work"), {recursive:true});
	writeFileSync(file, bytes, {flag:"wx",mode:0o600});
	return JSON.parse(bytes).entries.length;
}

function current(entry, plan) {
	if (!/^[a-z][a-z0-9-]{0,62}$/.test(entry.id)) return false;
	const path = ".work/" + entry.id + ".yaml";
	return plan.get(entry.id) === entry.row && stat(path)?.isFile() && hash(read(path)) === entry.checkpoint;
}
export function legacyInventory() {
	if (!stat(snapshot)) return [];
	const data = JSON.parse(read(snapshot));
	if (data.version !== 1 || !Array.isArray(data.entries)) throw new Error("Invalid legacy snapshot");
	return data.entries;
}
export function legacyIssue(state) {
	const entry = legacyInventory().find(e => e.id === state.change && e.status === state.status);
	if (entry && current(entry, rows("."))) return entry.reason;
}
export function legacyDebt() {
	const plan = rows(".");
	return legacyInventory().filter(e => current(e,plan)).map(({id,status,reason}) => ({id,status,reason}));
}
