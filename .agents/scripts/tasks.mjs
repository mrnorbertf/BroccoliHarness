import { resolveExtensions, milestones } from "./extensions.mjs";
import { existsSync, lstatSync, readFileSync, readdirSync } from "node:fs";
import { createHash } from "node:crypto";
import { parse } from "yaml";

// Product workflows may insert local stages but must preserve these milestones.
export const routes = Object.keys(milestones);
export const read = (path) => readFileSync(path, "utf8");
export function ensure(condition, message) {
	if (!condition) throw new Error(message);
}
// Gate logic always sees the base route. A variant may only add stages.
export function taskStages(state) {
	if (!state.workflow) return route(state.route);
	if (state.status === "done" && state.workflowOwners) return Object.keys(state.workflowOwners);
	const ext = resolveExtensions();
	const variant = ext.workflows[state.workflow];
	ensure(variant?.extends === state.route && state.extensionDigest === ext.digest,
		"Workflow extension changed. Restore the pinned configuration before resuming.");
	return variant.stages;
}

export function stageGuide(stage, ext = resolveExtensions()) {
	return ext.stages[stage]?.path ?? `.agents/stages/${stage}/CONTEXT.md`;
}
export function roleGuide(role, ext = resolveExtensions()) {
	return ext.roles[role]?.path ?? `.codex/agents/${role}.toml`;
}

export function route(name) {
	return projectRoute(name, read, roleFor);
}

export function projectRoute(name, load, owner) {
	ensure(routes.includes(name), `Routes: ${routes.join(", ")}`);
	const { stages } = parse(load(`.agents/workflows/${name}.yaml`), { maxAliasCount: 0 });
	ensure(
		stages.length && new Set(stages).size === stages.length,
		"Empty route or duplicate stage",
	);
	for (const stage of stages) {
		ensure(/^[a-z]+$/.test(stage), "Invalid stage ID");
		owner(stage);
	}
	const required = milestones[name];
	ensure(
		stages[0] === required[0] && stages.at(-1) === required.at(-1) &&
			stages.filter((stage) => required.includes(stage)).join(",") === required.join(","),
		`Route ${name} requires this order ${required.join(" → ")}`,
	);
	if (name !== "research")
		ensure(
			stages.at(-2) === "verify" && stages.at(-1) === "deliver",
			"Required verify → deliver",
		);
	return stages;
}

// A small change can fold the lead's initial analysis into start. Always
// validate the complete project route first, including any local stages.
export function compactSolo(state, stages = taskStages(state)) {
	return !state.workflow && state.mode === "solo" && state.size === "small" && state.route !== "research" &&
		!state.roles?.length && !state.scope?.some(s => !["backend", "web", "vite", "e2e"].includes(s)) &&
		stages.length === milestones[state.route].length;
}

export function roleFor(stage) {
	if (!Object.values(milestones).some(names=>names.includes(stage))) {
		const extra = resolveExtensions().stages[stage];
		if (extra) return extra.owner;
	}
	return projectOwner(stage, read, existsSync);
}

export function projectOwner(stage, load, exists) {
	const body = load(`.agents/stages/${stage}/CONTEXT.md`);
	const role = body.match(/\.codex\/agents\/(\w+)\.toml/)?.[1];
	ensure(
		role && exists(`.codex/agents/${role}.toml`),
		`No role for ${stage}`,
	);
	return role;
}

// Keep client IDs intact: /root/a/map and /root/b/map are distinct workers.
export const agentId = /^(?:[a-zA-Z0-9][a-zA-Z0-9_-]{0,99}|\/root(?:\/[a-zA-Z0-9][a-zA-Z0-9_-]{0,99})+)$/;
export const sessionKey = (id) => createHash("sha256").update(id).digest("hex");

// A task-local parent tag, never the raw thread ID or its global fingerprint.
export const contextKey = (task, session) => sessionKey(task + ":" + session).slice(0, 16);
export const modelSlug = (name) =>
	typeof name === "string" && /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,95}$/.test(name) ? name : undefined;

export function modeOf(state) {
	const mode = state.mode ?? "auto";
	ensure(["solo", "auto", "team"].includes(mode), "Modes: solo, auto, team");
	return mode;
}

export function loadTask(id) {
	const file = `.work/${id}.yaml`;
	ensure(lstatSync(file).isFile(), "Expected a regular file");
	const state = parse(read(file));
	ensure(
		state.version === 1 && state.change === id && Array.isArray(state.history),
		"Invalid checkpoint",
	);
	return state;
}

// A retry starts a new attempt, even when it returns to the same stage.
export function attempt(state) {
	return state.history.findLastIndex(
		(entry) => !["work", "finish", "cancel"].includes(entry.action),
	);
}

export function currentCrew(state) {
	const crew = new Map();
	for (const item of state.history.slice(attempt(state) + 1))
		crew.set(item.agent, item);
	return crew;
}

export function taskIds() {
	if (!lstatSync(".work", { throwIfNoEntry: false })?.isDirectory()) return [];
	return readdirSync(".work")
		.filter((name) => /^[a-z][a-z0-9-]{0,62}\.yaml$/.test(name))
		.map((name) => name.slice(0, -5));
}
