import {
	lstatSync, mkdirSync, mkdtempSync, readdirSync, renameSync, writeFileSync,
} from "node:fs";
import { basename, resolve } from "node:path";
import { usageReport } from "./usage.mjs";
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

const isDuration = (value) => Number.isSafeInteger(value) && value >= 0;

export function verificationTiming(event) {
	const timing = ["verify", "integration"].includes(event.action) ? event.verification : undefined;
	if (!["focused", "full"].includes(timing?.level) || typeof timing.reason !== "string" ||
		!isDuration(timing.durationMs) || !Array.isArray(timing.steps)) return undefined;
	const { level, reason, durationMs, steps } = timing;
	return {
		level, reason, durationMs,
		...(isDuration(timing.sourceDurationMs) ? { sourceDurationMs: timing.sourceDurationMs } : {}),
		steps: steps.filter(step => typeof step?.name === "string" && isDuration(step.durationMs) &&
			["passed", "failed", "reused"].includes(step.status))
			.map(({ name, durationMs, status, sourceEvidence }) => ({ name, durationMs, status,
				...(status === "reused" && typeof sourceEvidence === "string" && /^run-[a-zA-Z0-9_-]+$/.test(sourceEvidence)
					? { sourceEvidence } : {}),
			})),
	};
}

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
	const last = state.history.findLast(event => event.action !== "integration");
	const lines = [
		`# ${state.change}`, "", plain(state.goal), "",
		`**${plain(state.status)}** · ${plain(state.route)} · ${plain(state.stage)}`, "",
	];
	if (state.status === "done") lines.push(plain(last.result), "");
	const { recommendation, effective, deviations } = state.adaptive ?? {};
	if (recommendation && effective) {
		const choices = plan => [plan.route, plan.mode, plan.size].map(plain).join(" · ");
		lines.push("## Adaptive plan", "", "Recommended — " + choices(recommendation), "",
			"Effective — " + choices(effective), "");
		for (const reason of [...(recommendation.reasons ?? []), ...(deviations ?? [])]) lines.push("- " + plain(reason));
		lines.push("");
	}
	lines.push(...usageReport(state.history, plain));
	lines.push("## Agent and stage results", "");
	for (const event of state.history) {
		if (["start", "work", "verify", "integration"].includes(event.action)) continue;
		if (event === last && state.status === "done" && !event.ds) continue;
		const owner = event.agent ? ` · ${plain(event.agent)} (${plain(event.role)})` : "";
		lines.push(`- **${plain(event.stage)}**${owner} · ${plain(event.action)} — ${plain(event.result)}`);
		if (event.ds) lines.push(`  - **Design** — ${plain(event.ds)}`);
	}
	const graphs = state.history.filter(event => event.evidenceGraph);
	if (graphs.length) {
		lines.push("", "## Graphify evidence", "");
		for (const { evidenceGraph:g } of graphs) {
			const file = basename(g.path);
			ensure(/^graph-[a-f0-9]{16}\.json$/.test(file),"Invalid evidence graph");
			lines.push(`- [Graphify ${plain(g.version)}](${file}) · ${g.nodes} nodes · ${g.links} links`);
		}
	}
	const attempts = state.history.filter(event => ["verify", "integration"].includes(event.action));
	if (!attempts.length) lines.push("", "No verification recorded.");
	for (const [index, event] of attempts.entries()) {
		const outcome = event.status === "active" ? "Passed" : event.status === "blocked" ? "Blocked" : "Unknown";
		lines.push("", `## Verification ${index + 1} · ${outcome}`, "",
			plain(event.at), "", `**Revision** — ${plain(event.revision)}`, "", plain(event.result), "");
		if (event.isolated !== undefined)
			lines.push("**Checkout** — " + (event.isolated ? "Disposable worktree" : "In place"), "");
		const timing = verificationTiming(event);
		if (timing) {
			lines.push(`**Checks** — ${timing.level === "full" ? "Full CI" : "Focused"} · ${timing.durationMs} ms`, "",
				plain(timing.reason), "");
			if (timing.sourceDurationMs !== undefined) lines.push("Original focused run · " + timing.sourceDurationMs + " ms", "");
			for (const step of timing.steps)
				lines.push(`- ${plain(step.name)} · ${step.status} · ${step.durationMs} ms` +
					(step.sourceEvidence ? " · " + plain(step.sourceEvidence) : ""));
			lines.push("");
		}
		if (event.scenarios?.length) {
			lines.push("### Scenario evidence", "");
			for (const row of event.scenarios) {
				const label = plain(row.name ?? state.change);
				const result = row.status === "manual" ? "Manual exception — " + plain(row.observation)
					: row.status === "missing" ? "Missing passing test"
					: plain(row.status) + " · " + plain(row.suite) + " · " + plain(row.test);
				lines.push("- **" + label + "** — " + result);
				if (row.observation && row.status !== "manual")
					lines.push("  - Manual observation — " + plain(row.observation));
			}
			lines.push("");
		}
		if (event.ds) lines.push(`**Interface checks** — ${plain(event.ds)}`, "");
		lines.push(...screens(dir, event.evidence));
	}
	const tmp = file + "." + process.pid;
	writeFileSync(tmp, lines.join("\n") + "\n", { flag: "wx", mode: 0o600 });
	renameSync(tmp, file);
	console.log("Workflow report", file);
}
