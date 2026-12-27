import { spawnSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join } from "node:path";
import { adoptedTool, readAdoption } from "./adopted.mjs";

const minimumNode = [24, 18, 0];
const pinnedPnpm = [11, 25, 0];
const minimumRust = [1, 98, 0];

function parseVersion(output) {
	const match = output.trim().match(/^(?:(?:cargo|rustc)\s+|v)?(\d+)\.(\d+)\.(\d+)(?=\s|$)/);
	return match?.slice(1).map(Number);
}

function compareVersion(actual, required) {
	for (const [index, value] of required.entries()) {
		if (actual[index] !== value) return actual[index] - value;
	}
	return 0;
}

export function preflight({ cwd = process.cwd(), env: inheritedEnv = process.env } = {}) {
	const env = { ...inheritedEnv };
	const problems = [];
	const versions = {};
	const probe = (tool) =>
		spawnSync(tool, ["--version"], { cwd, env, encoding: "utf8", timeout: 10_000 });

	function check(tool, result, version, hint, pinned = false) {
		const actual = result.status === 0 ? parseVersion(result.stdout) : undefined;
		if (actual) versions[tool] = actual.join(".");
		if (!actual || (pinned ? compareVersion(actual, version) !== 0 : compareVersion(actual, version) < 0)) {
			const need = version.join(".") + (pinned ? "" : " or newer");
			const found = actual ? " (found " + actual.join(".") + ")" : " is missing or unavailable";
			problems.push(tool + found + ". Use " + tool + " " + need + ". " + hint);
		}
	}

	check("Node", { status: 0, stdout: process.version }, minimumNode,
		"Activate the project version in your Node version manager.");
	let adoption;
	try { adoption = readAdoption(cwd); }
	catch (error) {
		problems.push(error.message);
		return { env, problems, versions };
	}
	if (adoption) {
		const tool = adoptedTool(adoption);
		if (!adoption.checks.length) problems.push("No native checks configured in .broccoli/adoption.json.");
		if (tool) {
			const result = probe(tool);
			if (result.status !== 0) problems.push(tool + " is missing or unavailable.");
			else versions[tool] = result.stdout.trim();
		}
		return { env, problems, versions };
	}
	const file = join(cwd, "package.json");
	const pkg = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
	if (pkg.packageManager?.startsWith("npm@")) {
		const pin = /^npm@(\d+)\.(\d+)\.(\d+)$/.exec(pkg.packageManager);
		if (!pin) problems.push("Pin npm as npm@major.minor.patch in package.json.");
		else check("npm", probe("npm"), pin.slice(1).map(Number),
			"Use the package manager pinned in package.json.", true);
		const upper = /(?:^|\s)<(\d+)$/.exec(pkg.engines?.node);
		if (upper && Number(process.versions.node.split(".")[0]) >= Number(upper[1]))
			problems.push("Use Node " + pkg.engines.node + " as declared in package.json.");
		return { env, problems, versions };
	}
	check("pnpm", probe("pnpm"), pinnedPnpm,
		"Install it with npm install --global pnpm@" + pinnedPnpm.join("."), true);

	let cargo = probe("cargo");
	let rustc = probe("rustc");
	if ([cargo, rustc].some(result => result.error?.code === "ENOENT")) {
		const cargoBin = join(env.CARGO_HOME || join(env.HOME || homedir(), ".cargo"), "bin");
		const path = env.PATH;
		env.PATH = path ? path + delimiter + cargoBin : cargoBin;
		if (cargo.error?.code === "ENOENT") cargo = probe("cargo");
		if (rustc.error?.code === "ENOENT") rustc = probe("rustc");
		if ([cargo, rustc].some(result => result.error?.code === "ENOENT")) {
			if (path === undefined) delete env.PATH;
			else env.PATH = path;
		}
	}
	const rustHint = "Install Rust with rustup, select the project toolchain and add Cargo's bin directory to PATH.";
	check("Cargo", cargo, minimumRust, rustHint);
	check("rustc", rustc, minimumRust, rustHint);
	return { env, problems, versions };
}

if (import.meta.main ?? (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)) {
	const args = process.argv.slice(2);
	if (args.length && (args.length !== 2 || args[0] !== "--run" || !/^[a-z][a-z:-]*$/.test(args[1]))) {
		console.error("Usage: node .agents/scripts/preflight.mjs [--run SCRIPT]");
		process.exitCode = 1;
	} else {
		const { env, problems, versions } = preflight();
		if (problems.length) {
			for (const problem of problems) console.error(problem);
			process.exitCode = 1;
		} else {
			console.log("Toolchain preflight passed");
			if (args.length) {
				const child = spawnSync(versions.npm ? "npm" : "pnpm", ["run", args[1]], { env, stdio: "inherit" });
				if (child.error) console.error(child.error.message);
				process.exitCode = child.status ?? 1;
			}
		}
	}
}
