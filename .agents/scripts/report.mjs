import {
	lstatSync, mkdirSync, mkdtempSync, readdirSync, renameSync, writeFileSync,
} from "node:fs";
import { basename, resolve } from "node:path";
import { ensure, read } from "./tasks.mjs";

const stat = (path) => lstatSync(path, { throwIfNoEntry: false });
function folder(id) {
	const dir = `.work/reports/${id}`;
	for (const path of [".work", ".work/reports", dir]) {
		if (!stat(path)) mkdirSync(path, { mode: 0o700 });
		ensure(stat(path).isDirectory(), "Expected local directory " + path);
	}
	return dir;
}

export function startEvidence(id) {
	try {
		const path = mkdtempSync(resolve(folder(id), "run-"));
		return { path, name: basename(path) };
	} catch {
		console.warn("Could not create screenshot directory. Continuing without captures.");
	}
}

// Checkpoint and test prose must never become embedded links or raw HTML.
const plain = (value) => String(value ?? "").replace(/\s+/g, " ").trim()
	.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
	.replace(/[\\`*_[\]~|]/g, "\\$&");

function screens(dir, name) {
	if (!name) return ["No screenshots recorded."];
	const path = dir + "/" + name;
	if (!/^run-[a-zA-Z0-9_-]+$/.test(name) || !stat(path)?.isDirectory())
		return ["Screenshot folder unavailable."];
	const lines = [];
	for (const file of readdirSync(path).sort((a, b) => a.localeCompare(b, "en", { numeric: true }))) {
		if (!/^[a-z0-9-]+\.json$/.test(file)) continue;
		const key = file.slice(0, -5);
		try {
			const meta = stat(path + "/" + file);
			const png = stat(path + "/" + key + ".png");
			ensure(meta?.isFile() && meta.size <= 16384 && png?.isFile() && png.size, "Missing capture");
			const { action, expected, observed } = JSON.parse(read(path + "/" + file));
			ensure([action, expected, observed].every(x => typeof x === "string" && x.trim()), "Missing annotation");
			lines.push(`### ${plain(action)}`, "",
				`**Expected** — ${plain(expected)}`, "", `**Observed** — ${plain(observed)}`, "",
				`![${plain(action)}](${name}/${key}.png)`, "");
		} catch {
			lines.push(`Screenshot unavailable for ${key}.`, "");
		}
	}
	return lines.length ? lines : ["No screenshots recorded."];
}

export function writeReport(state) {
	const dir = folder(state.change);
	const file = dir + "/report.md";
	const last = state.history.at(-1);
	const lines = [
		`# ${state.change}`, "", plain(state.goal), "",
		`**${plain(state.status)}** · ${plain(state.route)} · ${plain(state.stage)}`, "",
	];
	if (state.status === "done") lines.push(plain(last.result), "");
	lines.push("## Agent and stage results", "");
	for (const event of state.history) {
		if (["start", "work", "verify"].includes(event.action)) continue;
		if (event === last && state.status === "done" && !event.ds) continue;
		const owner = event.agent ? ` · ${plain(event.agent)} (${plain(event.role)})` : "";
		lines.push(`- **${plain(event.stage)}**${owner} · ${plain(event.action)} — ${plain(event.result)}`);
		if (event.ds) lines.push(`  - **Design** — ${plain(event.ds)}`);
	}
	const attempts = state.history.filter(event => event.action === "verify");
	if (!attempts.length) lines.push("", "No verification recorded.");
	for (const [index, event] of attempts.entries()) {
		const outcome = event.status === "active" ? "Passed" : event.status === "blocked" ? "Blocked" : "Unknown";
		lines.push("", `## Verification ${index + 1} · ${outcome}`, "",
			plain(event.at), "", `**Revision** — ${plain(event.revision)}`, "", plain(event.result), "");
		if (event.isolated !== undefined)
			lines.push("**Checkout** — " + (event.isolated ? "Disposable worktree" : "In place"), "");
		if (event.ds) lines.push(`**Interface checks** — ${plain(event.ds)}`, "");
		lines.push(...screens(dir, event.evidence));
	}
	const tmp = file + "." + process.pid;
	writeFileSync(tmp, lines.join("\n") + "\n", { flag: "wx", mode: 0o600 });
	renameSync(tmp, file);
	console.log("Workflow report", file);
}
