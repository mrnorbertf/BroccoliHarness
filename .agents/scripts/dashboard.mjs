import { legacyIssue } from "./legacy.mjs";
import { completionIssue } from "./roadmap.mjs";
import { verificationTiming } from "./report.mjs";
import { stageExecution } from "./execution.mjs";
import { createServer } from "node:http";
import { lstatSync, readFileSync } from "node:fs";
import {
	attempt,
	compactSolo,
	ensure,
	loadTask,
	modeOf,
	modelSlug,
	roleFor,
	taskStages,
	taskIds,
} from "./tasks.mjs";

const assets = new Map([
	["/", ["index.html", "text/html"]],
	["/dashboard.css", ["dashboard.css", "text/css"]],
	["/dashboard.js", ["dashboard.js", "text/javascript"]],
]);

function validEvent(event) {
	return typeof event?.at === "string" && Number.isFinite(Date.parse(event.at)) &&
		typeof event.stage === "string" && typeof event.action === "string" &&
		typeof event.result === "string" &&
		(event.agent === undefined || typeof event.agent === "string") &&
		(event.role === undefined || typeof event.role === "string");
}

function implementationTime(history) {
	let total;
	for (const [index, from] of history.slice(0, -1).entries()) {
		const to = history[index + 1];
		if (to.stage !== "implement" || from.status === "blocked") continue;
		const entering = from.action === "pass" || from.action === "back";
		if (from.stage === "implement" || entering) {
			const elapsed = Date.parse(to.at) - Date.parse(from.at);
			if (elapsed >= 0) total = (total ?? 0) + elapsed;
		}
	}
	return total;
}

function snapshot(id) {
	const task = loadTask(id);
	const { goal, stage } = task;
	const issue = task.status === "done" && completionIssue(task);
	const acceptanceDebt = legacyIssue(task);
	const needsReverification = Boolean(acceptanceDebt && task.status === "done");
	const status = issue || needsReverification ? "blocked" : task.status;
	const full = taskStages(task);
	const selected = compactSolo(task, full) ? full.slice(full.indexOf("implement")) : full;
	const stages = selected.map((name) => ({
		name,
		role: task.workflowOwners?.[name] ?? roleFor(name),
	}));
	ensure(
		typeof goal === "string" && stages.some((item) => item.name === stage) &&
			["active", "blocked", "done"].includes(status) &&
			task.history.length &&
			task.history.every(validEvent),
		"Invalid state",
	);
	const attemptIndex = attempt(task);
	let visit = -1;
	const runs = [];
	const events = task.history.map((event, index) => {
		const { at, stage, action, result, agent, role, context } = event;
		const verification = verificationTiming(event);
		if (verification) runs.push(verification);
		if (!["work", "finish", "cancel"].includes(action)) visit = index;
		return {
			at, stage, action, result, agent, role, context, verification, attempt: visit,
			current: status === "active" && index > attemptIndex && stage === task.stage,
		};
	});
	const file = `.work/${id}.events`;
	if (lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
		for (const line of readFileSync(file, "utf8").split("\n")) {
			if (!line) continue;
			try {
				const event = JSON.parse(line);
				if (!validEvent(event) || event.at < task.history[0].at) continue;
				const { at, stage, action, result, agent, role, attempt } = event;
				events.push({
					at,
					stage,
					action,
					result,
					agent,
					role,
					codex: true,
					attempt: Number.isInteger(attempt) ? attempt : undefined,
					model: modelSlug(event.model),
					context: event.context,
					current: status === "active" && attempt === attemptIndex && stage === task.stage,
				});
			} catch {
				/* A partial write is retried on the next refresh. */
			}
		}
	}
	events.sort((a, b) => a.at.localeCompare(b.at));
	if (issue && !needsReverification) {
		const last = events.findLast(event => !event.codex);
		if (last) last.result = "Acceptance blocked — " + issue + ". Recorded result — " + last.result;
	}
	return {
		id,
		goal,
		stage,
		status,
		acceptanceDebt,
		needsReverification: needsReverification || undefined,
		mode: modeOf(task),
		size: ["small", "medium", "large"].includes(task.size) ? task.size : undefined,
		route: task.route,
		stages,
		...stageExecution(stages, events),
		events: events.slice(-100).reverse(),
		timing: runs.length ? {
			implementationMs: implementationTime(task.history),
			verificationMs: runs.reduce((sum, run) => sum + run.durationMs, 0),
			attempts: runs.length,
			latest: runs.at(-1),
		} : undefined,
	};
}

// Retain parsed snapshots only while the backing files are unchanged.
function snapshotKey(id) {
	return [`.work/${id}.yaml`, `.work/${id}.events`, "ROADMAP.md", ".work/legacy-acceptance.json"]
		.map((file) => {
			const stat = lstatSync(file, { throwIfNoEntry: false });
			return stat ? [stat.ino, stat.mtimeMs, stat.size].join(":") : "";
		})
		.join("/");
}

export function board(cache = new Map()) {
	const tasks = [],
		errors = [];
	const ids = new Set(taskIds());
	for (const id of cache.keys()) if (!ids.has(id)) cache.delete(id);
	for (const id of ids) {
		try {
			const key = snapshotKey(id);
			if (cache.get(id)?.key !== key)
				cache.set(id, { key, task: snapshot(id) });
			tasks.push(cache.get(id).task);
		} catch {
			errors.push(id);
		}
	}
	tasks.sort((a, b) => b.events[0]?.at.localeCompare(a.events[0]?.at));
	return { tasks, errors };
}

export function dashboard() {
	const cache = new Map();
	return createServer((req, res) => {
		res.setHeader("Cache-Control", "no-store");
		res.setHeader(
			"Content-Security-Policy",
			"default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
		);
		res.setHeader("X-Content-Type-Options", "nosniff");
		res.setHeader("Cross-Origin-Resource-Policy", "same-origin");
		const host = `127.0.0.1:${req.socket.localPort}`;
		if (
			req.headers.host !== host ||
			(req.headers.origin && req.headers.origin !== "http://" + host) ||
			(req.url !== "/" && req.headers["sec-fetch-site"] === "cross-site")
		) {
			res.writeHead(403).end();
			return;
		}
		if (req.method !== "GET") return res.writeHead(405).end();
		try {
			if (req.url === "/favicon.ico") return res.writeHead(204).end();
			if (req.url === "/api/tasks") {
				const json = JSON.stringify(board(cache));
				return res
					.writeHead(200, { "Content-Type": "application/json" })
					.end(json);
			}
			if (!assets.has(req.url)) return res.writeHead(404).end();
			const [file, type] = assets.get(req.url);
			const body = readFileSync(
				new URL("../dashboard/dist/" + file, import.meta.url),
			);
			res
				.writeHead(200, { "Content-Type": type + "; charset=utf-8" })
				.end(body);
		} catch {
			res.writeHead(500).end();
		}
	});
}

if (import.meta.main) {
	const server = dashboard();
	server.listen(Number(process.argv[2] ?? 4317), "127.0.0.1", () => {
		console.log(`BroccoliHarness • http://127.0.0.1:${server.address().port}`);
	});
}
