import { createServer } from "node:http";
import { lstatSync, readFileSync } from "node:fs";
import {
	attempt,
	ensure,
	loadTask,
	modeOf,
	roleFor,
	route,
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

function snapshot(id) {
	const task = loadTask(id);
	const { goal, stage, status } = task;
	const stages = route(task.route).map((name) => ({
		name,
		role: roleFor(name),
	}));
	ensure(
		typeof goal === "string" && stages.some((item) => item.name === stage) &&
			["active", "blocked", "done"].includes(status) &&
			task.history.length &&
			task.history.every(validEvent),
		"Invalid state",
	);
	const attemptIndex = attempt(task);
	const events = task.history.map(
		({ at, stage, action, result, agent, role }, index) => ({
			at,
			stage,
			action,
			result,
			agent,
			role,
			current: index > attemptIndex,
		}),
	);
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
					current: attempt === attemptIndex && stage === task.stage,
				});
			} catch {
				/* A partial write is retried on the next refresh. */
			}
		}
	}
	events.sort((a, b) => a.at.localeCompare(b.at));
	const crew = new Map();
	for (const event of events) {
		if (!event.current || !event.agent || status !== "active") continue;
		const job = crew.get(event.agent) ?? { agent: event.agent };
		job.at = event.at;
		if (event.codex) {
			job.tool = event.result;
			job.role ??= event.role;
			if (!["finish", "cancel"].includes(job.action)) job.action = event.action;
		} else {
			Object.assign(job, {
				role: event.role,
				result: event.result,
				action: event.action,
			});
			if (event.action !== "work") delete job.tool;
		}
		crew.set(job.agent, job);
	}
	return {
		id,
		goal,
		stage,
		status,
		mode: modeOf(task),
		route: task.route,
		stages,
		crew: [...crew.values()],
		events: events.slice(-100).reverse(),
	};
}

// Retain parsed snapshots only while the backing files are unchanged.
function snapshotKey(id) {
	return ["yaml", "events"]
		.map((ext) => {
			const stat = lstatSync(`.work/${id}.${ext}`, { throwIfNoEntry: false });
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
