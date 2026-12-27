import { spawnSync } from "node:child_process";
import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ensure } from "./tasks.mjs";
import { markdownProse } from "./scenario-evidence.mjs";

const profile = ".broccoli/application.json";
const name = /^[a-z][a-z0-9-]{0,62}$/;
const note = value => typeof value === "string" && value.trim().length >= 3 && value.length <= 300 && !/[\r\n]/.test(value);
const startup = /^(start|dev|api|serve|preview|desktop|electron|tauri)(:|$)/;
const modes = ["real", "stub", "unverified"];

function local(root, path) {
	let file = root;
	const parts = path.split("/");
	for (const [index, part] of parts.entries()) {
		file = join(file, part);
		const stat = lstatSync(file, { throwIfNoEntry: false });
		if (!stat) return;
		ensure(index < parts.length - 1 ? stat.isDirectory() : stat.isFile() && stat.nlink === 1 && stat.size <= 262144,
			"Missing application proof or unsafe file " + path);
	}
	return readFileSync(file, "utf8");
}

function baseline(cwd, state, path) {
	if (!/^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(state.verificationBase)) return;
	const git = spawnSync("git", ["show", state.verificationBase + ":" + path], { cwd, encoding: "utf8" });
	if (git.status === 0) return git.stdout;
}

function proposal(cwd, state) {
	const text = local(cwd, "changes/" + state.change + "/proposal.md") ?? "";
	return markdownProse(text).split(/\r?\n/).filter(line => /^\s*(?:- )?Required real integration:/i.test(line))
		.map(line => line.slice(line.indexOf(":") + 1).trim());
}

// A candidate cannot shed a launch or provider requirement by removing its
// profile or start script. A library with only a test command remains a library.
export function applicationRequired({ state, cwd, plan }) {
	if (proposal(cwd, state).length) return true;
	const changed = plan.files ?? [];
	const app = state.scope?.some(scope => ["web","ui","backend","api","async","e2e","ai","mcp","vite"].includes(scope)) ||
		changed.some(file => /^(?:apps|src|app|server|e2e|desktop|electron|packages|backend|frontend)\//.test(file) ||
			file === profile || file === "package.json" || /^[^/]+\.(?:[cm]?[jt]sx?|rs|py|html|vue|svelte)$/.test(file)) ||
		!changed.length || state.roles?.includes("release");
	if (!app) return false;
	if (local(cwd, profile) !== undefined || baseline(cwd, state, profile) !== undefined) return true;
	if (!["product", "adopted"].includes(plan.project)) return false;
	return [local(cwd, "package.json"), baseline(cwd, state, "package.json")].some(body =>
		body && Object.keys(JSON.parse(body).scripts ?? {}).some(key => startup.test(key)));
}

function requirements(cwd, state) {
	const real = new Set(proposal(cwd, state));
	const recovery = new Set();
	ensure([...real].every(key => name.test(key)), "Invalid required real integration in proposal");
	for (const body of [baseline(cwd, state, profile), local(cwd, profile)]) {
		if (body === undefined) continue;
		const config = JSON.parse(body);
		ensure(config?.version === 1 && Object.keys(config).every(key => ["version","real","recovery"].includes(key)) &&
			Array.isArray(config.real ?? []) && Array.isArray(config.recovery ?? []), "Invalid application profile");
		for (const key of config.real ?? []) {
			ensure(typeof key === "string" && name.test(key), "Invalid real integration in application profile");
			real.add(key);
		}
		for (const key of config.recovery ?? []) {
			ensure(["data","background"].includes(key), "Invalid recovery requirement in application profile");
			recovery.add(key);
		}
	}
	return { real, recovery };
}

// Only check outputs from the fresh evidence directory allocated by verify.
// There is no network, credential lookup, provider selection or implicit consent.
export function applicationProof({ state, cwd, actor, sha, evidenceDir }) {
	const report = actor.application = { status: "blocked", integrations: [] };
	try {
		const required = requirements(cwd, state);
		ensure(evidenceDir && lstatSync(evidenceDir, { throwIfNoEntry: false })?.isDirectory(), "Missing application evidence directory");
		const body = local(evidenceDir, "application-proof.v1.json");
		ensure(body, "Missing application proof. Run a launch and recovery probe during the check");
		const data = JSON.parse(body);
		ensure(data?.version === 1 && sha && data.revision === sha, "Application proof belongs to another candidate");
		const { startup, smoke, logs, recovery, integrations } = data;
		ensure(startup?.ready === true && Number.isInteger(startup.status) && startup.status >= 200 && startup.status < 300,
			"Application startup did not reach ready");
		report.startup = { ready: true, status: startup.status };
		ensure(smoke?.passed === true && note(smoke.action) && note(smoke.observed), "Missing or failed application smoke");
		report.smoke = { action: smoke.action, observed: smoke.observed };
		ensure(note(logs?.source) && logs.errors === 0, "Application logs missing or contain unexpected errors");
		report.logs = { source: logs.source, errors: logs.errors };
		ensure(Number.isSafeInteger(recovery?.failed) && recovery.failed >= 0, "Missing recovery failure count");
		report.recovery = { failed: recovery.failed };
		ensure(recovery.failed === 0, "Application recovery failed count " + recovery.failed);
		for (const [key, count] of [["data", "restored"], ["background", "completed"]]) {
			const row = recovery[key];
			if (!required.recovery.has(key) && row === "not-applicable") {
				report.recovery[key] = row;
				continue;
			}
			ensure(Number.isSafeInteger(row?.expected) && row.expected > 0 && row[count] === row.expected &&
				(row.failed ?? 0) === 0, "Missing or incomplete " + key + " recovery");
			report.recovery[key] = { expected: row.expected, [count]: row[count] };
		}
		ensure(Array.isArray(integrations) && integrations.length <= 100, "Missing integration inventory");
		const seen = new Set();
		for (const item of integrations) {
			ensure(typeof item?.name === "string" && name.test(item.name) && !seen.has(item.name) && modes.includes(item.mode),
				"Invalid or duplicate integration observation");
			seen.add(item.name);
			const row = { name: item.name, mode: item.mode, passed: item.passed === true };
			if (note(item.observed)) row.observed = item.observed;
			if (note(item.reason)) row.reason = item.reason;
			report.integrations.push(row);
			if (item.mode === "real" && row.passed && row.observed) required.real.delete(item.name);
			else {
				ensure(!required.real.has(item.name), "Required real integration " + item.name + " unavailable. " +
					(row.reason ?? "Obtain authorization and verify the actual provider outcome"));
				ensure(row.reason || (item.mode === "stub" && row.observed), "Explain unverified integration " + item.name);
			}
		}
		ensure(!required.real.size, "Missing required real integration " + [...required.real].join(", "));
		report.status = "passed";
	} catch (error) {
		report.reason = error instanceof SyntaxError ? "Invalid application profile or proof JSON" : error.message;
		return report.reason;
	}
}
