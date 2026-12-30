import {
	lstatSync, readFileSync, mkdirSync, mkdtempSync, readdirSync, renameSync, writeFileSync,
} from "node:fs";
import { createHash } from "node:crypto";
import { basename, resolve } from "node:path";
import { completionIssue } from "./roadmap.mjs";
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

// Keep reviewed images after the task tree is cleaned up. CI captures
// have a separate lifetime and may be reused across verification attempts.
export function saveReview(id, cwd, actor) {
	const dir = folder(id);
	for (const shot of actor.screenshots) {
		const bytes = readFileSync(resolve(cwd, shot.file));
		const file = dir + "/review-" + shot.sha256 + ".png";
		ensure(createHash("sha256").update(bytes).digest("hex") === shot.sha256, "UI screenshot changed during review");
		if (!stat(file)) writeFileSync(file, bytes, { flag: "wx", mode: 0o600 });
		else ensure(stat(file).isFile() && readFileSync(file).equals(bytes), "Invalid reviewed screenshot archive");
	}
}

// Checkpoint and test prose must never become embedded links or raw HTML.
const plain = (value) => String(value ?? "").replace(/\s+/g, " ").trim()
	.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;")
	.replace(/[\\`*_[\]~|]/g, "\\$&");

const isDuration = (value) => Number.isSafeInteger(value) && value >= 0;

export function verificationTiming(event) {
	const timing = ["verify", "integration", "series"].includes(event.action) ? event.verification : undefined;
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

function applicationLines(check) {
	if (!check) return ["Application startup, recovery and real integrations have no recorded observations for this run.", ""];
	const lines = ["### Application checks · " + plain(check.status), ""];
	if (check.reason) lines.push("**Blocker** — " + plain(check.reason), "");
	if (check.startup) lines.push("- Startup · HTTP " + plain(check.startup.status));
	if (check.smoke) lines.push("- Smoke · " + plain(check.smoke.action) + " → " + plain(check.smoke.observed));
	if (check.logs) lines.push("- Logs · " + plain(check.logs.source) + " · errors " + plain(check.logs.errors));
	if (check.recovery) {
		lines.push("- Failed recovery jobs · " + plain(check.recovery.failed));
		for (const [key, count] of [["data", "restored"], ["background", "completed"]]) {
			const row = check.recovery[key];
			if (row) lines.push("- Recovery · " + key + " · " + (row === "not-applicable" ? "Not applicable" :
				plain(row[count]) + " of " + plain(row.expected) + " " + count));
		}
	}
	for (const item of check.integrations ?? []) {
		const outcome = item.mode === "unverified" ? "unverified" : item.passed ? "passed" : "failed";
		lines.push("- " + plain(item.name) + " · " + plain(item.mode) + " · " + outcome +
			(item.observed ? " · " + plain(item.observed) : "") + (item.reason ? " · " + plain(item.reason) : ""));
	}
	if (!check.integrations?.length) lines.push("- No integration result recorded.");
	return [...lines, ""];
}

export function writeReport(state) {
	const dir = folder(state.change);
	const file = dir + "/report.md";
	const last = state.history.findLast(event => !["integration", "series"].includes(event.action));
	const issue = state.status === "done" && completionIssue(state);
	const lines = [
		`# ${state.change}`, "", plain(state.goal), "",
		`**${plain(issue ? "blocked" : state.status)}** · ${plain(state.route)} · ${plain(state.stage)}`, "",
	];
	if (issue) lines.push("**Acceptance invalid** — " + plain(issue), "");
	else if (state.status === "done") lines.push(plain(last.result), "");
	const { recommendation, effective, deviations } = state.adaptive ?? {};
	if (recommendation && effective) {
		const choices = plan => [plan.route, plan.mode, plan.size].map(plain).join(" · ");
		lines.push("## Adaptive plan", "", "Recommended — " + choices(recommendation), "",
			"Effective — " + choices(effective), "");
		for (const reason of [...(recommendation.reasons ?? []), ...(deviations ?? [])]) lines.push("- " + plain(reason));
		lines.push("");
	}
	const plan = state.verificationPlan;
	if (Array.isArray(plan?.criteria)) {
		lines.push("## Verification plan", "",
			"**Planned groups** — " + plain(plan.groups?.join(", ")), "",
			"**Planning reason** — " + plain(plan.reason), "");
		for (const row of plan.criteria)
			lines.push("- **Criterion** — " + plain(row.criterion),
				"  - Check — " + plain(row.check),
				"  - Fixture — " + plain(row.fixture),
				"  - Expected evidence — " + plain(row.evidence));
		lines.push("");
	}
	lines.push(...usageReport(state.history, plain));
	lines.push("## Agent and stage results", "");
	for (const event of state.history) {
		if (["start", "work", "verify", "integration", "series"].includes(event.action)) continue;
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
	const attempts = state.history.filter(event => ["verify", "integration", "series"].includes(event.action));
	if (!attempts.length) lines.push("", "No verification recorded.");
	for (const [index, event] of attempts.entries()) {
		const failed = event.application?.status === "blocked" || event.verification?.steps?.some(step => !["passed","reused"].includes(step.status)) ||
			event.scenarios?.some(row => row.status === "missing");
		const outcome = event.status === "blocked" || failed ? "Blocked" :
			event.status === "active" && event.verification?.steps?.length ? "Passed" : "Unverified";
		lines.push("", `## Verification ${index + 1} · ${outcome}`, "",
			plain(event.at), "", `**Revision** — ${plain(event.revision)}`, "", plain(event.result), "");
		const purpose = event.action === "series" ? "Series integration" : event.action === "integration" ? "Integration" : index ? "Verification retry" : "Verification";
		lines.push("**Run** — " + purpose +
			(event.sharedFrom ? " · shared CI from " + plain(event.sharedFrom) : "") +
			(index < attempts.length - 1 ? " · historical" : ""), "");
		const changes = event.checkChanges;
		if (Array.isArray(changes?.selected)) {
			for (const [key, label] of [
				["selected", "Selected groups"],
				["added", "Added to selection"],
				["removed", "No longer selected separately"],
			]) {
				if (changes[key]?.length)
					lines.push("**" + label + "** — " + plain(changes[key].join(", ")), "");
			}
			lines.push("**Selection reason** — " + plain(changes.reason), "");
		}
		if (event.failedExpectations)
			lines.push("**Failed checks** — " + plain(event.failedExpectations.failures.join(", ")) +
				" · " + plain(event.failedExpectations.detail), "");
		if (event.expectationChange) {
			const change = event.expectationChange;
			lines.push("**Expectation change** — " + plain(change.reason), "",
				"**Original failure** — " + plain(change.original.revision) + " · " +
					plain(change.original.failures.join(", ")), "",
				"**Independent review** — " + plain(change.reviewer) + " · " + plain(change.review), "");
		}
		lines.push(...applicationLines(event.application));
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
		for (const shot of event.screenshots ?? []) {
			if (/^[a-f0-9]{64}$/.test(shot.sha256))
				lines.push("![Reviewed " + (shot.surface ? plain(shot.surface) + " · " + plain(shot.state) + " · " : "") +
					plain(shot.width) + " px](review-" + shot.sha256 + ".png)", "");
		}
		if (event.screenshots) lines.push("### Automated captures", "");
		lines.push(...screens(dir, event.evidence));
	}
	if (attempts.length) lines.push("## Limits", "",
		"Manual notes describe what a reviewer reported. A simulated response does not establish a real integration. Only the recorded checks and scenarios were exercised.", "");
	const tmp = file + "." + process.pid;
	writeFileSync(tmp, lines.join("\n") + "\n", { flag: "wx", mode: 0o600 });
	renameSync(tmp, file);
	console.log("Workflow report", file);
}
