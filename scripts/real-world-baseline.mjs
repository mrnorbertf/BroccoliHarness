import { verificationFeedback } from "./verification-feedback.mjs";
import { closeSync, constants, fstatSync, lstatSync, openSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { parse } from "yaml";
import { projectEvents } from "../.agents/scripts/feedback.mjs";
import { categories } from "../.agents/scripts/feedback-snapshot.mjs";
import { verificationTiming } from "../.agents/scripts/report.mjs";

const usage = "node scripts/real-world-baseline.mjs ROOT [--usage FILE] [ROOT [--usage FILE] ...]";
const statuses = ["active", "blocked", "done"];
const counts = keys => Object.fromEntries(keys.map(key => [key, 0]));

function readRegular(path) {
	const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
	try {
		const info = fstatSync(fd);
		if (!info.isFile() || info.nlink !== 1) throw new Error();
		return readFileSync(fd, "utf8");
	} finally {
		closeSync(fd);
	}
}

function inputs(args) {
	const projects = [];
	for (let i = 0; i < args.length; i++) {
		const root = args[i];
		if (!root || root.startsWith("--")) throw new Error();
		let file;
		if (args[i + 1] === "--usage") {
			file = args[i + 2];
			if (!file || file.startsWith("--")) throw new Error();
			i += 2;
		}
		projects.push({ root, file });
	}
	if (!projects.length) throw new Error();
	return projects;
}

function summaryUsage(file) {
	let data;
	try {
		if (file) data = JSON.parse(readRegular(file));
	} catch {
		// Optional inputs can fail independently of workflow history.
	}
	const tokenCount = value => Number.isSafeInteger(value) && value >= 0 ? value : null;
	const cost = data?.costUsd;
	return { inputTokens: tokenCount(data?.inputTokens), outputTokens: tokenCount(data?.outputTokens),
		costUsd: Number.isFinite(cost) && cost >= 0 ? cost : null };
}

function references(summary, value) {
	if (typeof value !== "string") return;
	if (/\bSKILL\.md\b|\.agents\/skills\//.test(value)) summary.skillMentions++;
	if (/\b(?:DESIGN|CONTEXT|AGENTS)\.md\b|\bdocs\/[^\s]+\.md\b/.test(value)) summary.guideMentions++;
	if (/https?:\/\//.test(value)) summary.externalMentions++;
}

function summaryFeedback(root, referenceCounts) {
	try {
		const records = projectEvents(root);
		if (!records) return null;
		const summary = counts(["workflow", "explicit", ...categories]);
		for (const row of records) {
			summary[row.source]++;
			if (row.source !== "explicit") continue;
			summary[row.category]++;
			for (const text of [row.observation, row.cause, row.proposal]) references(referenceCounts, text);
		}
		return summary;
	} catch {
		return null;
	}
}

function timeline(history) {
	if (history[0]?.action !== "start" || history.length < 2) return;
	const times = history.map(event => typeof event.at === "string" ? Date.parse(event.at) : NaN);
	if (times.some((at, i) => !Number.isFinite(at) || (i > 0 && at < times[i - 1])) ||
		history.some(event => !statuses.includes(event.status))) return;
	return times;
}

function hasRecordedReviewer(history) {
	const revision = history.at(-1).revision;
	if (typeof revision !== "string" || !revision) return false;
	const implementers = new Set(history.filter(event => event.action === "work" && event.role === "implementer")
		.map(event => event.agent));
	const assignments = new Set();
	const verify = history.findLastIndex(event => event.action === "verify" && event.status === "active" &&
		event.revision === revision);
	if (verify < 0) return false;
	let reviewed = false;
	for (const event of history.slice(0, verify)) {
		if (["back", "reclassify"].includes(event.action)) reviewed = false;
		if (!["work", "finish", "cancel"].includes(event.action)) {
			assignments.clear();
			continue;
		}
		const { agent, role, action } = event;
		if (!agent || agent === "lead" || implementers.has(agent) || role !== "reviewer" ||
			event.revision !== revision) continue;
		if (action === "work") assignments.add(agent);
		if (action === "finish" && assignments.has(agent)) reviewed = true;
		if (action !== "work") assignments.delete(agent);
	}
	return reviewed;
}

function addTask(row, history) {
	const { time, activity, evidence } = row;
	const times = timeline(history);
	if (times) {
		time.timedTasks++;
		time.elapsedMs += times.at(-1) - times[0];
	}
	if (history.at(-1).status === "done") {
		row.tasks.done++;
		row.tasks[hasRecordedReviewer(history) ? "doneWithRecordedReviewer" : "doneWithoutRecordedReviewer"]++;
	}
	for (const [i, event] of history.entries()) {
		if (event.action === "work") {
			activity.work++;
			if (event.agent === "lead") activity.leadWork++;
		}
		if (event.action === "finish") {
			activity.finish++;
			if (event.agent === "lead") activity.leadFinish++;
		}
		if (event.action === "cancel") activity.cancel++;
		if (event.action === "back") activity.returns++;
		if (event.action === "reclassify") activity.reclassifications++;
		if (event.action === "block") activity.blocks++;
		if (event.action === "resume") activity.resumes++;
		references(row.references, event.result);
		references(row.references, event.ds);

		const attempt = ["verify", "integration", "series"].includes(event.action);
		if (attempt) {
			evidence.attempts++;
			if (event.status === "blocked") evidence.blockedAttempts++;
			if (event.status === "active") evidence.passedAttempts++;
			if (typeof event.evidence === "string" && event.evidence) evidence.capturePointers++;
			for (const scenario of Array.isArray(event.scenarios) ? event.scenarios : []) {
				if (["passed", "reused", "manual", "missing"].includes(scenario?.status))
					evidence[scenario.status + "Scenarios"]++;
			}
		}
		const timing = verificationTiming(event);
		const gap = times && i > 0 ? times[i] - times[i - 1] : 0;
		const blocked = history[i - 1]?.status === "blocked";
		if (blocked) time.blockedMs += gap;
		if (!timing) continue;
		for (const step of timing.steps) evidence[step.status + "Steps"]++;
		time.timedVerificationRuns++;
		time.reportedVerificationMs += timing.durationMs;
		const allocated = blocked ? 0 : Math.min(timing.durationMs, gap);
		time.verificationMs += allocated;
		time.unallocatedVerificationMs += timing.durationMs - allocated;
	}
}

function summarize(work, root, file, cohort) {
	const row = {
		cohort,
		tasks: counts(["read", "unreadable", "done", "doneWithRecordedReviewer", "doneWithoutRecordedReviewer"]),
		time: counts(["elapsedMs", "blockedMs", "verificationMs", "otherMs", "timedTasks",
			"reportedVerificationMs", "timedVerificationRuns", "unallocatedVerificationMs"]),
		activity: counts(["work", "finish", "leadWork", "leadFinish", "cancel", "returns", "reclassifications", "blocks", "resumes"]),
		evidence: counts(["attempts", "blockedAttempts", "passedAttempts", "capturePointers",
			"passedSteps", "failedSteps", "reusedSteps", "passedScenarios", "reusedScenarios", "manualScenarios", "missingScenarios"]),
		references: counts(["skillMentions", "guideMentions", "externalMentions"]),
	};
	const tasks = [];
	for (const name of readdirSync(work).sort()) {
		if (!/^[a-z][a-z0-9-]{0,62}\.yaml$/.test(name)) continue;
		let state;
		try {
			// YAML warnings can quote the private source line.
			state = parse(readRegular(join(work, name)), { logLevel: "error" });
		} catch {
			// Continue across independent checkpoints even if one is unreadable.
		}
		if (state?.version !== 1 || state.change !== name.slice(0, -5) ||
			!Array.isArray(state.history) || !state.history.length ||
			state.history.some(event => typeof event?.action !== "string")) {
			row.tasks.unreadable++;
			continue;
		}
		row.tasks.read++;
		addTask(row, state.history);
		tasks.push({ history: state.history, times: timeline(state.history) });
	}
	const { time } = row;
	time.otherMs = time.elapsedMs - time.blockedMs - time.verificationMs;
	if (!time.timedTasks) {
		time.elapsedMs = time.blockedMs = time.verificationMs = time.otherMs = null;
	} else if (!time.timedVerificationRuns) {
		time.verificationMs = null;
	}
	if (!time.timedVerificationRuns) time.reportedVerificationMs = time.unallocatedVerificationMs = null;
	row.verificationFeedback = verificationFeedback(tasks);
	row.feedback = summaryFeedback(root, row.references);
	row.usage = summaryUsage(file);
	return row;
}

function main(args) {
	if (args.length === 1 && args[0] === "--help") {
		console.log(usage);
		return;
	}
	const seen = new Set();
	const cohorts = inputs(args).map(({ root, file }, index) => {
		const canonical = realpathSync(root);
		const work = join(canonical, ".work");
		if (seen.has(canonical) || !lstatSync(work).isDirectory()) throw new Error();
		seen.add(canonical);
		return summarize(work, canonical, file, index + 1);
	});
	console.log(JSON.stringify({ version: 1, cohorts }, null, 2));
}

try {
	main(process.argv.slice(2));
} catch {
	console.error("Expected distinct readable project roots with local .work directories. " + usage);
	process.exitCode = 1;
}
