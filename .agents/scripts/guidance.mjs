import { createHash } from "node:crypto";
import { closeSync, constants, fstatSync, lstatSync, openSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { parse } from "yaml";
import { basename, join, resolve } from "node:path";
import { ensure } from "./tasks.mjs";

import { coreScopes, includesSkill, resolveExtensions, skillRegistry } from "./extensions.mjs";
export const knownScopes = coreScopes;

// Never import code or follow links from the selected checkout.
export function project(root) {
	function local(path, directory = false) {
		if (!path || /[\\\x00-\x1f]/.test(path)) return;
		let file = root;
		const parts = path.split("/");
		for (const [i, part] of parts.entries()) {
			if (!part || part === "." || part === "..") return;
			file = join(file, part);
			const stat = lstatSync(file, { throwIfNoEntry: false });
			if (!stat) return;
			if (directory || i < parts.length - 1) {
				if (!stat.isDirectory()) return;
			} else if (!stat.isFile() || stat.nlink !== 1 || stat.size > 256 * 1024) return;
		}
		return file;
	}
	function read(path) {
		const file = local(path);
		return file ? readFileSync(file, "utf8") : "";
	}
	function names(path) {
		const dir = local(path, true);
		return dir ? readdirSync(dir).sort().slice(0, 150) : [];
	}
	return { read, names, local };
}

const projectLessons = ".broccoli/knowledge/project.md";
const destinations = {
	skill: ".agents/skills/broccoli-verify/SKILL.md",
	guide: "docs/operations.md",
	reference: "docs/architecture.md",
};
export const prefix = "- Reviewed lesson · ";
const sensitive = /password|secret|token|credential|bearer|private|api[ _-]?key|\u043f\u0430\u0440\u043e\u043b|\u0441\u0435\u043a\u0440\u0435\u0442|\u0442\u043e\u043a\u0435\u043d|ignore .*instructions|[a-z0-9]{24}/i;
function valid(scope, lesson, evidence, allowed) {
	return allowed.includes(scope) && /^\p{L}[\p{L}0-9 ,.-]{11,139}$/u.test(lesson) &&
		!sensitive.test(lesson + " " + evidence) &&
		/^(?:docs|apps|tests|e2e|crates|src)\/(?:[\w-]+\/){0,10}[\w-]+(?:\.(?:spec|test))?\.(?:md|rs|mjs|[jt]sx?)#L[1-9]\d{0,5}$/.test(evidence) &&
		[prefix + scope, lesson, evidence].join(" · ").length <= 221;
}

function fingerprint(files, evidence) {
	const [source, line] = evidence.split("#L");
	const text = files.read(source).split("\n")[Number(line) - 1]?.trim();
	if (text) return createHash("sha256").update(text).digest("hex").slice(0, 16);
}

export function guidance(files, scopes, budget = 16, registry) {
	const sources = [];
	if (!registry) {
		const text = files.read(".agents/skill-sources.yaml");
		registry = text ? skillRegistry(text) : {};
	}
	const paths = [projectLessons, destinations.guide, destinations.reference];
	if (includesSkill(registry, "broccoli-verify"))
		paths.splice(1, 0, destinations.skill);
	for (const path of paths) {
		for (const excerpt of files.read(path).split("\n").reverse()) {
			if (!excerpt.startsWith(prefix)) continue;
			const fields = excerpt.slice(prefix.length).split(" · ");
			if (fields.length !== 4 || !scopes.includes(fields[0]) || !valid(fields[0], fields[1], fields[2], scopes)) continue;
			if (budget === 0) return sources;
			budget--;
			if (fingerprint(files, fields[2]) === fields[3])
				sources.push({ path, excerpt });
		}
	}
	return sources;
}

const normalize = text => text.toLowerCase().replace(/[^\p{L}0-9]/gu, "");
// Never follow a path supplied by a checkout. Only accept reciprocal Git metadata
// beneath the expected ancestor, paired with the workflow registration token.
function feedbackOrigin() {
	const cwd = process.cwd();
	const root = resolve("../../..");
	const id = basename(cwd);
	if (cwd !== join(root, ".work/trees", id)) return;
	const files = project(root);
	const tree = ".work/trees/" + id;
	const pointer = files.read(tree + "/.git").trimEnd();
	const admin = ".git/worktrees/" + basename(pointer);
	const error = "Cannot verify task worktree registration";
	ensure(/^[a-z][a-z0-9-]*$/.test(id) && /^\.git\/worktrees\/[a-z0-9-]+$/.test(admin) &&
		pointer === "gitdir: " + join(root, admin) &&
		files.read(admin + "/gitdir").trimEnd() === join(cwd, ".git"), error);
	let task;
	try {
		task = parse(files.read(".work/" + id + ".yaml"), { maxAliasCount: 0 });
	} catch {
		throw new Error(error);
	}
	const { token, attempt } = task?.worktree ?? {};
	ensure(task?.change === id && typeof token === "string" && token &&
		files.read(admin + "/broccoli-task") === token && Number.isSafeInteger(attempt) && attempt > 0 &&
		files.read(admin + "/HEAD").trimEnd() === "ref: refs/heads/codex/" + id + (attempt > 1 ? "-" + attempt : ""), error);
	return root;
}

function checkJournal(root, lesson) {
	const journal = join(root, ".work/feedback.jsonl");
	const work = lstatSync(join(root, ".work"), { throwIfNoEntry: false });
	ensure(!work || work.isDirectory(), "Unsafe feedback directory");
	const log = lstatSync(journal, { throwIfNoEntry: false });
	if (log) {
		ensure(log.isFile() && log.nlink === 1 && log.size <= 32 * 1024 * 1024, "Cannot check private feedback safely");
		for (const row of readFileSync(journal, "utf8").split("\n")) {
			if (!row.trim()) continue;
			let entry;
			try { entry = JSON.parse(row); } catch { throw new Error("Invalid private feedback"); }
			for (const value of [entry?.observation, entry?.proposal, entry?.cause]) {
				if (typeof value !== "string") continue;
				const raw = normalize(value);
				const wording = normalize(lesson);
				ensure(!(raw.length >= 8 && wording.includes(raw)) && !raw.includes(wording),
					"Rewrite private feedback before review");
			}
		}
	}
}

export function promote(args) {
	const [scope, kind, lesson, reviewed, evidence] = args;
	ensure(args.length === 5 && reviewed === "--reviewed" && Object.hasOwn(destinations, kind) &&
		valid(scope, lesson, evidence, [...knownScopes, ...resolveExtensions().scopes]), "Expected scoped, sanitized guidance and reviewed evidence");
	const files = project(".");
	const digest = fingerprint(files, evidence);
	ensure(digest, "Missing local evidence");
	checkJournal(".", lesson);
	const origin = feedbackOrigin();
	if (origin) checkJournal(origin, lesson);
	ensure(!guidance(files, [scope], Infinity).some(s => normalize(s.excerpt.split(" · ")[2]) === normalize(lesson)),
		"Already promoted");
	const target = kind === "skill" && (files.local(".broccoli", true) || files.local(".agents/managed.json"))
		? projectLessons : destinations[kind];
	ensure(files.local(target), "Unsafe or missing destination");
	const record = "\n" + prefix + [scope, lesson, evidence, digest].join(" · ") + "\n";
	const fd = openSync(target, constants.O_WRONLY | constants.O_APPEND | constants.O_NOFOLLOW);
	try {
		const stat = fstatSync(fd);
		ensure(stat.isFile() && stat.nlink === 1 && stat.size + Buffer.byteLength(record) <= 256 * 1024,
			"Unsafe or oversized destination");
		writeFileSync(fd, record);
	} finally {
		closeSync(fd);
	}
	console.log("Review the diff in", target);
}
