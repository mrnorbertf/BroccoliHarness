import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";

export const adoptionPath = ".broccoli/adoption.json";
const jsManagers = ["npm", "pnpm", "yarn", "bun"];

export function parseAdoption(body) {
	const profile = JSON.parse(body);
	if (!profile || profile.version !== 1 || ![...jsManagers, "python", "cargo", "none"].includes(profile.manager) ||
		!Array.isArray(profile.checks) || profile.checks.length > 32)
		throw new Error("Invalid " + adoptionPath);
	const { manager, checks } = profile;
	const seen = new Set();
	for (const command of checks) {
		if (!Array.isArray(command) || !command.every(arg => typeof arg === "string"))
			throw new Error("Expected an adopted check command array");
		const [exe, ...args] = command;
		const valid = jsManagers.includes(manager)
			? exe === manager && args.length === 2 && args[0] === "run" && /^[A-Za-z0-9_][\w:.-]{0,127}$/.test(args[1])
			: manager === "python" ? exe === "python3" && args[0] === "-m" &&
				(args.length === 2 && args[1] === "pytest" ||
					args[1] === "unittest" && args[2] === "discover" &&
						(args.length === 3 || args.length === 5 && args[3] === "-s" && args[4] === "tests"))
			: manager === "cargo" && exe === "cargo" && args.length === 1 && args[0] === "test";
		const key = JSON.stringify(command);
		if (!valid || seen.has(key)) throw new Error("Invalid or duplicate adopted check for " + manager);
		seen.add(key);
	}
	return { version: 1, manager, checks };
}

export function readAdoption(cwd) {
	const folder = lstatSync(join(cwd, ".broccoli"), { throwIfNoEntry: false });
	if (!folder) return;
	if (!folder.isDirectory()) throw new Error("Expected a local .broccoli directory");
	const file = join(cwd, adoptionPath);
	const stat = lstatSync(file, { throwIfNoEntry: false });
	if (!stat) return;
	if (!stat.isFile() || stat.size > 64 * 1024) throw new Error("Invalid " + adoptionPath);
	return parseAdoption(readFileSync(file, "utf8"));
}

export function preserveChecks(baseline, candidate) {
	if (!baseline) return;
	if (candidate?.manager !== baseline.manager || baseline.checks.some(command =>
		!candidate.checks.some(value => JSON.stringify(value) === JSON.stringify(command))))
		throw new Error("The candidate removed or changed baseline adopted checks");
}

export function adoptedTool(profile) {
	return profile.manager === "none" ? undefined : profile.manager === "python" ? "python3" : profile.manager;
}
