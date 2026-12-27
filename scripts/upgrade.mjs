import { selectSkills } from "./components.mjs";
import { createHash } from "node:crypto";
import {
	chmodSync, linkSync, lstatSync, mkdirSync, readFileSync, readdirSync, renameSync, rmdirSync, rmSync, writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parse } from "yaml";

export const manifestPath = ".agents/managed.json";
const versionPath = ".agents/VERSION";
const lock = ".broccoli-upgrade";
const hash = data => createHash("sha256").update(data).digest("hex");
const stat = path => lstatSync(path, { throwIfNoEntry: false });
const core = path => path === "docs/extension-layer.md" || path === "docs/artifacts.md" ||
	/^\.(agents|codex)\/(?:[a-zA-Z0-9_-][a-zA-Z0-9._-]*\/)*[a-zA-Z0-9_-][a-zA-Z0-9._-]*$/.test(path);

function inventory(files, version) {
	const entries = [...files].filter(([path]) => core(path)).map(([path, body]) => [path, hash(body)]);
	return { version, files: Object.fromEntries(entries.sort(([a], [b]) => a < b ? -1 : 1)) };
}

export function markManaged(output, version, skills) {
	output.set(versionPath, version + "\n");
	output.set(manifestPath, JSON.stringify({...inventory(output, version), skills}, null, 2) + "\n");
}

// Reject linked parents as well as symlink, hard-link and device leaves.
// The target's own JS is never executed, including during a first upgrade.
export function local(root, path) {
	let dir = root;
	for (const segment of path.split("/").slice(0, -1)) {
		dir = join(dir, segment);
		const info = stat(dir);
		if (!info) return;
		if (!info.isDirectory()) throw new Error("Unsafe directory: " + dir);
	}
	const file = join(root, path);
	const info = stat(file);
	if (!info) return;
	if (!info.isFile() || info.nlink !== 1) throw new Error("Unsafe file: " + path);
	return readFileSync(file);
}

export function checkIdle(root) {
	const work = join(root, ".work");
	const info = stat(work);
	if (!info) return;
	if (!info.isDirectory()) throw new Error("Unsafe .work directory");
	for (const file of readdirSync(work)) {
		if (file.endsWith(".writer")) throw new Error("Busy workflow: " + file);
		if (!/^[a-z][a-z0-9-]{0,62}\.yaml$/.test(file)) continue;
		const state = parse(local(root, ".work/" + file).toString(), { maxAliasCount: 0 });
		if (state?.status !== "done") throw new Error("Unfinished workflow: " + file);
	}
}

export function previous(root, version, raw) {
	const installed = local(root, versionPath)?.toString().trim();
	if (!installed || !/^\d+\.\d+\.\d+$/.test(installed))
		throw new Error("Missing or invalid Broccoli version in " + root);
	const before = installed.split(".").map(Number);
	const after = version.split(".").map(Number);
	const diff = before.findIndex((value, i) => value !== after[i]);
	if (diff !== -1 && before[diff] > after[diff]) throw new Error("Refusing to downgrade " + installed);
	if (!raw && installed !== "0.6.0")
		throw new Error("Missing " + manifestPath + ". Restore the recorded install before upgrading.");
	// Only the audited 0.6.0 release predates inventories. Never infer ownership
	// by hashing a consumer's checkout or loading code from it.
	const data = JSON.parse(raw ?? readFileSync(new URL("./managed-0.6.0.json", import.meta.url)));
	if (data.version !== installed || data.files?.[versionPath] !== hash(installed + "\n"))
		throw new Error("Installation manifest/version mismatch");
	for (const [path, digest] of Object.entries(data.files)) {
		if (!core(path) || path.toLowerCase() === manifestPath || typeof digest !== "string" || !/^[a-f0-9]{64}$/.test(digest))
			throw new Error("Invalid managed entry: " + path);
	}
	return data;
}

// Keep the old bytes on the target filesystem until the manifest is installed
// last. An interrupted update leaves the lock and backups for manual recovery.
export function apply(root, changes, validate) {
	const journal = join(root, lock);
	mkdirSync(journal, { mode: 0o700 });
	const applied = [], dirs = [];
	let cleanup = true;
	try {
		writeFileSync(join(journal, "paths.json"), JSON.stringify(changes.map(c => c.path)));
		checkIdle(root);
		for (const [i, { path, old, body }] of changes.entries()) {
			const dest = join(root, path);
			const backup = join(journal, String(i));
			const current = local(root, path);
			if (old === undefined ? current !== undefined : !current?.equals(old))
				throw new Error("Concurrent change to " + path);
			const created = mkdirSync(dirname(dest), { recursive: true });
			if (created) {
				const parents = [];
				for (let dir = dirname(dest); dir !== created; dir = dirname(dir)) parents.push(dir);
				dirs.push(created, ...parents.reverse());
			}
			if (old) renameSync(dest, backup);
			const entry = { dest, backup, old, path };
			applied.push(entry);
			if (body !== undefined) {
				const mode = old ? stat(backup).mode & 0o777 : undefined;
				writeFileSync(dest, body, { flag: "wx", mode });
				entry.written = Buffer.from(body);
				if (mode !== undefined) chmodSync(dest, mode);
			}
		}
		validate?.();
	} catch (error) {
		try {
			const conflicts = [];
			for (const { dest, backup, old, path, written } of applied.reverse()) {
				const current = local(root, path);
				if (current && (!written || !current.equals(written))) {
					conflicts.push(path);
					continue;
				}
				if (current) rmSync(dest);
				if (old) linkSync(backup, dest);
			}
			if (conflicts.length) throw new Error("Concurrent change to " + conflicts.join(", "));
			for (const dir of dirs.reverse()) rmdirSync(dir);
		} catch (recovery) {
			cleanup = false;
			throw new Error(error.message + ". Restore backups in " + journal + ": " + recovery.message);
		}
		throw error;
	} finally {
		if (cleanup) rmSync(journal, { recursive: true, force: true });
	}
	// Remove only empty skill directories after the transaction succeeds.
	for (const {path, body} of changes) {
		if (body !== undefined || !path.startsWith(".agents/skills/")) continue;
		for (let dir = dirname(path); dir.startsWith(".agents/skills"); dir = dirname(dir)) {
			try { rmdirSync(join(root, dir)); } catch { break; }
		}
	}
}

export function upgrade(source, version, target, dryRun, choice) {
	const root = resolve(target);
	if (!stat(root)?.isDirectory()) throw new Error("Expected an existing project directory");
	if (stat(join(root, lock))) throw new Error("Check unfinished upgrade in " + join(root, lock));
	checkIdle(root);
	const raw = local(root, manifestPath);
	const prior = previous(root, version, raw);
	const files = new Map();
	for (const path of readFileSync(join(source, "templates/files.txt"), "utf8").trim().split("\n")) {
		if (!core(path)) continue;
		const body = local(source, path);
		if (!body || files.has(path) || path === manifestPath || path === versionPath)
			throw new Error("Invalid core template: " + path);
		files.set(path, body);
	}
	const skills = choice ?? prior.skills;
	selectSkills(files, skills);
	// Matching bytes do not transfer ownership of a pre-existing project file.
	for (const [path, body] of files) {
		if (!Object.hasOwn(prior.files, path) && local(root, path)?.equals(Buffer.from(body))) files.delete(path);
	}
	markManaged(files, version, skills);
	const changes = [], conflicts = [];
	for (const path of new Set([...Object.keys(prior.files), ...files.keys()])) {
		const old = local(root, path), body = files.get(path);
		if (body !== undefined && old?.equals(Buffer.from(body))) continue;
		if (!old && body === undefined) continue;
		if (path !== manifestPath && (old ? hash(old) : undefined) !== prior.files[path]) {
			conflicts.push(path);
			continue;
		}
		changes.push({ path, old, body });
	}
	if (conflicts.length) throw new Error("Managed file conflicts. No files written:\n" + conflicts.join("\n"));
	if (changes.length && !dryRun) apply(root, changes);
	console.log(`${dryRun ? "Preview" : "Upgrade"} ${prior.version} → ${version} · ${changes.length} changes`);
	for (const { path, old, body } of changes)
		console.log(!old ? "add" : body ? "update" : "remove", path);
}
