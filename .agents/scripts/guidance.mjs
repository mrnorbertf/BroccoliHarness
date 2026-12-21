import { createHash } from "node:crypto";
import { closeSync, constants, fstatSync, lstatSync, openSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ensure } from "./tasks.mjs";

export const knownScopes =
	"backend api async web vite ui e2e ai mcp search analogs creative landing visualize".split(" ");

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

const destinations = {
	skill: ".agents/skills/broccoli-verify/SKILL.md",
	guide: "docs/operations.md",
	reference: "docs/architecture.md",
};
export const prefix = "- Reviewed lesson · ";
const sensitive = /password|secret|token|credential|bearer|private|api[ _-]?key|парол|секрет|токен|ignore .*instructions|[a-z0-9]{24}/i;
function valid(scope, lesson, evidence) {
	return knownScopes.includes(scope) && /^\p{L}[\p{L}0-9 ,.-]{11,139}$/u.test(lesson) &&
		!sensitive.test(lesson + " " + evidence) &&
		/^(?:docs|apps|tests|e2e|crates|src)\/(?:[\w-]+\/){0,10}[\w-]+(?:\.(?:spec|test))?\.(?:md|rs|mjs|[jt]sx?)#L[1-9]\d{0,5}$/.test(evidence) &&
		[prefix + scope, lesson, evidence].join(" · ").length <= 221;
}

function fingerprint(files, evidence) {
	const [source, line] = evidence.split("#L");
	const text = files.read(source).split("\n")[Number(line) - 1]?.trim();
	if (text) return createHash("sha256").update(text).digest("hex").slice(0, 16);
}

export function guidance(files, scopes, budget = 16) {
	const sources = [];
	for (const path of Object.values(destinations)) {
		for (const excerpt of files.read(path).split("\n").reverse()) {
			if (!excerpt.startsWith(prefix)) continue;
			const fields = excerpt.slice(prefix.length).split(" · ");
			if (fields.length !== 4 || !scopes.includes(fields[0]) || !valid(...fields)) continue;
			if (budget === 0) return sources;
			budget--;
			if (fingerprint(files, fields[2]) === fields[3])
				sources.push({ path, excerpt });
		}
	}
	return sources;
}

const normalize = text => text.toLowerCase().replace(/[^\p{L}0-9]/gu, "");
export function promote(args) {
	const [scope, kind, lesson, reviewed, evidence] = args;
	ensure(args.length === 5 && reviewed === "--reviewed" && Object.hasOwn(destinations, kind) &&
		valid(scope, lesson, evidence), "Expected scoped, sanitized guidance and reviewed evidence");
	const files = project(".");
	const digest = fingerprint(files, evidence);
	ensure(digest, "Missing local evidence");
	const journal = ".work/feedback.jsonl";
	const work = lstatSync(".work", { throwIfNoEntry: false });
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
	ensure(!guidance(files, [scope], Infinity).some(s => normalize(s.excerpt.split(" · ")[2]) === normalize(lesson)),
		"Already promoted");
	const target = destinations[kind];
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
