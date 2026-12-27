// The companion owns one trusted working directory for its entire lifetime.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	existsSync,
	lstatSync,
	readFileSync,
	readlinkSync,
	realpathSync,
	mkdirSync,
	cpSync,
	copyFileSync,
	constants,
} from "node:fs";
import { join, resolve, dirname } from "node:path";
import { parse } from "yaml";
import { integrationBlockers, readRoadmap, saveRoadmap } from "../.agents/scripts/roadmap.mjs";
import { taskIds } from "../.agents/scripts/tasks.mjs";

export function check(condition, reason) {
	if (!condition) throw new Error(reason);
}
export const digest = (text) => createHash("sha256").update(text).digest("hex");
const runner = ".agents/scripts/workflow.mjs";
function read(cwd, name) {
	const file = join(cwd, name);
	if (!existsSync(file)) return "";
	check(lstatSync(file).isFile() && realpathSync(file) === file, "Unsafe project file: " + name);
	return readFileSync(file, "utf8");
}
export function taskFile(cwd, id) {
	const body = read(cwd, ".work/" + id + ".yaml");
	if (!body) return null;
	const result = parse(body);
	check(
		result?.version === 1 && result.change === id && Array.isArray(result.history),
		"Invalid checkpoint for " + id,
	);
	return result;
}
function git(cwd, args, extra = {}) {
	const p = spawnSync("git", args, { cwd, encoding: "utf8", maxBuffer: 32 * 1024 * 1024, ...extra });
	check(p.status === 0, p.stderr?.trim().slice(-500) || "Git failed");
	return extra.raw ? p.stdout : p.stdout.trimEnd();
}
export function fingerprint(cwd) {
	const head = git(cwd, ["rev-parse", "HEAD"]);
	const paths = git(cwd, ["ls-files", "-z", "--modified", "--others", "--exclude-standard"])
		.split("\0")
		.filter(Boolean);
	const sum = createHash("sha256")
		.update(head)
		.update(git(cwd, ["diff", "--cached", "--raw", "--no-abbrev"]));
	for (const name of paths.sort()) {
		const file = join(cwd, name);
		const stat = lstatSync(file, { throwIfNoEntry: false });
		sum.update(JSON.stringify([name, stat?.mode, stat?.size]));
		if (stat?.isFile()) sum.update(readFileSync(file));
		if (stat?.isSymbolicLink()) sum.update(readlinkSync(file));
	}
	return sum.digest("hex");
}
export function identity(cwd) {
	let common;
	try {
		common = realpathSync(git(cwd, ["rev-parse", "--path-format=absolute", "--git-common-dir"]));
	} catch {
		common = cwd;
	}
	const { dev, ino, birthtimeMs } = lstatSync(common);
	return digest(JSON.stringify([cwd, common, dev, ino, birthtimeMs]));
}
export function project() {
	const cwd = process.cwd();
	const { items, text } = readRoadmap();
	const checkpoints = new Map();
	for (const id of taskIds()) checkpoints.set(id, taskFile(cwd, id));
	const version =
		read(cwd, ".agents/VERSION").trim() ||
		JSON.parse(read(cwd, "package.json") || "{}").version ||
		"unknown";
	let warning = "";
	if (!/^0\.(3\.1|[45678]\.\d+)$/.test(version) || !existsSync(join(cwd, runner)))
		warning = "Unsupported Broccoli version. Viewing only.";
	try {
		if (
			realpathSync(git(cwd, ["rev-parse", "--show-toplevel"])) !== cwd ||
			!git(cwd, ["rev-parse", "HEAD"])
		)
			throw new Error();
	} catch {
		warning = "Use the root of a Git checkout with a commit to start work.";
	}
	if (existsSync(".work") && !lstatSync(".work").isDirectory()) warning = "Unsafe workflow directory.";
	// Detached workers do not inherit the initiating checkout's local checkpoints.
	const availability = new Map();
	for (const row of items.values()) {
		if (row.section === "Next" || row.section === "Now")
			row.waiting.push(...integrationBlockers(row, items, availability));
	}
	const tree = warning ? "" : fingerprint(cwd);
	const stamp = digest(JSON.stringify([text, [...checkpoints], tree]));
	return { items, checkpoints, version, warning, stamp, tree };
}
// The v1 roadmap library uses the process directory. Keep the switch synchronous.
export function replaceBrief(cwd, id, expected, next) {
	const before = process.cwd();
	try {
		process.chdir(cwd);
		const { items, text, lines } = readRoadmap();
		const row = items.get(id);
		check(
			row && row.title === expected && row.section === "Now",
			"The roadmap changed. Reconcile the approved criterion.",
		);
		check(
			next.trim() && !/^\((?:after|после) /.test(next.trim()),
			"Keep dependencies separate from criteria.",
		);
		lines[row.index] =
			lines[row.index].slice(0, -row.title.length) + next.trim().replace(/[\r\n]+/g, " ");
		saveRoadmap({ text, output: lines.join(text.includes("\r\n") ? "\r\n" : "\n") });
		return readRoadmap().items.get(id).title;
	} finally {
		process.chdir(before);
	}
}
export function workflow(cwd, action, id, ...args) {
	// Newer runners automatically isolate launches. This service already owns
	// the selected checkout or a detached worker. Older runners lack the flag.
	if (action === "start" && read(cwd, runner).includes("--worktree")) args.push("--worktree", "off");
	const p = spawnSync(process.execPath, [runner, action, id, ...args], {
		cwd,
		encoding: "utf8",
		timeout: 30000,
	});
	check(p.status === 0, p.stderr?.trim().slice(-500) || "Workflow command failed");
}
export function verify(cwd, id, ds) {
	return new Promise((resolve, reject) => {
		const args = [
			runner,
			"verify",
			id,
			"Requested from the optional workspace",
			...(ds ? ["--ds", ds] : []),
		];
		const child = spawn(process.execPath, args, { cwd, stdio: ["ignore", "pipe", "pipe"] });
		let tail = "";
		for (const stream of [child.stdout, child.stderr])
			stream.on("data", (d) => {
				tail = (tail + d).slice(-2000);
			});
		child.on("error", reject);
		child.on("close", (code) =>
			code === 0 ? resolve() : reject(new Error(tail || "Verification failed")),
		);
	});
}
export function report(cwd, id) {
	return read(cwd, ".work/reports/" + id + "/report.md").slice(0, 16000);
}
export function cleanBase(cwd) {
	check(!git(cwd, ["status", "--porcelain"]), "Parallel work requires a clean, committed base.");
	return git(cwd, ["rev-parse", "HEAD"]);
}
export function isolate(root, path) {
	const base = git(root, ["rev-parse", "HEAD"]);
	mkdirSync(resolve(path, ".."), { recursive: true, mode: 0o700 });
	git(root, ["worktree", "add", "--detach", path, base]);
	// A dependent worker needs the accepted, possibly uncommitted changes too.
	const patch = changes(root, base);
	if (patch.trim()) git(path, ["apply", "-"], { input: patch });
	copyFileSync(join(root, "ROADMAP.md"), join(path, "ROADMAP.md"));
	// Bootstrap the runner only. Never share a mutable dependency tree.
	for (const dep of ["yaml", "smol-toml"]) {
		const dir = join(root, "node_modules", dep);
		const dest = join(path, "node_modules", dep);
		check(
			!existsSync(dirname(dest)) || lstatSync(dirname(dest)).isDirectory(),
			"Unsafe dependency directory.",
		);
		if (existsSync(dir))
			cpSync(realpathSync(dir), dest, { recursive: true, errorOnExist: true, force: false });
	}
	return git(root, ["write-tree"], {
		env: { ...process.env, GIT_INDEX_FILE: join(root, ".work", "workspace-index") },
	});
}
export function changes(cwd, base = "HEAD") {
	// Include new files without touching the developer's index.
	const index = join(cwd, ".work", "workspace-index");
	mkdirSync(join(cwd, ".work"), { recursive: true });
	const env = { ...process.env, GIT_INDEX_FILE: index };
	git(cwd, ["read-tree", base], { env });
	git(cwd, ["check-ignore", ".work/workspace-index"]);
	git(cwd, ["add", "-A", "--", ".", ":!ROADMAP.md"], { env });
	return git(cwd, ["diff", "--cached", "--no-ext-diff", "--binary", base, "--", ".", ":!ROADMAP.md"], {
		env,
		raw: true,
	});
}
export function integrate(root, work, id, base) {
	check(!existsSync(join(root, ".work", id + ".yaml")), "A manual workflow already owns this goal.");
	const source = taskFile(work, id);
	check(
		source?.stage === "verify" && source.status === "active",
		"Candidate must reach verification first.",
	);
	const patch = changes(work, base);
	check(patch.trim(), "The worker has no changes to integrate.");
	git(root, ["apply", "--check", "-"], { input: patch });
	git(root, ["apply", "-"], { input: patch });
	// Import the intact checkpoint as on a machine handoff. The project runner
	// performs the Next → Now transition and revalidates the integration tree.
	mkdirSync(join(root, ".work"), { recursive: true });
	copyFileSync(
		join(work, ".work", id + ".yaml"),
		join(root, ".work", id + ".yaml"),
		constants.COPYFILE_EXCL,
	);
	workflow(root, "back", id, "verify", "Recheck the integrated candidate on its current base");
}
