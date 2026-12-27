import { resolveExtensions } from "./extensions.mjs";
import { lstatSync, readFileSync } from "node:fs";
import {
	attempt,
	currentCrew,
	ensure,
	roleFor, roleGuide,
	route,
	routes,
} from "./tasks.mjs";

const checks = {
	explorer: {
		stages: ["discovery", "diagnose", "collect"],
		reason: "find the owner, writes and tests",
	},
	contract: {
		stages: ["verify", "compare"],
		reason: "compare versions of API, consumers and MCP",
	},
	reviewer: {
		stages: ["verify"],
		reason: "review requirements, risks and implementation",
	},
	release: {
		stages: ["deliver"],
		reason: "check release readiness and rollback",
	},
};

function applies(role, stage, workflow) {
	if (role === "explorer" && workflow === "research")
		return stage === "collect";
	return checks[role].stages.includes(stage);
}

export function validateRoles(state, stages) {
	if (state.roles === undefined) return;
	ensure(
		Array.isArray(state.roles) &&
			state.roles.length &&
			new Set(state.roles).size === state.roles.length,
		"Expected unique entries in --roles",
	);
	for (const role of state.roles) {
		ensure(
			Object.hasOwn(checks, role) &&
				stages.some((s) => applies(role, s, state.route)),
			`Role ${role} is unavailable on route ${state.route}`,
		);
	}
}

// A supplemental review never replaces the owner declared in the stage contract.
export function showRoles({ stage, scope = [], roles = [], route: workflow }) {
	if (!workflow)
		ensure(
			Object.hasOwn(resolveExtensions().stages,stage) || routes.some((name) => route(name).includes(stage)),
			"Unknown stage",
		);
	console.log("Stage owner", roleGuide(roleFor(stage)));
	for (const [role, check] of Object.entries(checks)) {
		if (!applies(role, stage, workflow)) continue;
		const required = roles.includes(role);
		if (
			role === "contract" &&
			!required &&
			scope.length &&
			!scope.some((s) => ["api", "mcp"].includes(s))
		)
			continue;
		console.log(
			required ? "required" : "optional",
			`.codex/agents/${role}.toml`,
			"—",
			check.reason,
		);
	}
}

// Optional client observations corroborate a review assignment. A stop on
// its own is never a result, and a previous attempt cannot attest a launch.
function observedReviewer(state, start, job) {
	const path = `.work/${state.change}.events`;
	if (!state.change || !lstatSync(path, { throwIfNoEntry: false })?.isFile()) return true;
	const index = attempt(state);
	const events = [];
	for (const line of readFileSync(path, "utf8").split("\n")) {
		if (!line) continue;
		let event;
		try { event = JSON.parse(line); } catch { continue; }
		if (event?.stage === state.stage && event.attempt === index &&
			["spawn", "stop"].includes(event.action) && event.agent !== "lead") events.push(event);
	}
	if (!events.length) return true;
	if (!start?.context || start.context !== job.context) return false;
	const matching = events.filter(e => e.agent === job.agent && e.context === start.context);
	const launch = matching.findLastIndex(e => e.action === "spawn");
	return launch >= 0 && matching[launch].role === "reviewer" &&
		matching.slice(launch + 1).some(e => e.action === "stop");
}

export function requiredRoles(state) {
	return (state.roles ?? []).filter((role) =>
		applies(role, state.stage, state.route),
	);
}

export function checkAssignments(state, revision) {
	const required = requiredRoles(state);
	const team = state.mode === "team";
	const crew = currentCrew(state);
	if (team) {
		const owner = roleFor(state.stage);
		// QA must inspect the same candidate from work to finish, even alone.
		if (state.stage === "verify" && owner === "qa") {
			required.unshift(owner);
		} else if (owner !== "lead") {
			ensure(
				[...crew.values()].some(
					(job) =>
						job.agent !== "lead" &&
						job.role === owner &&
						job.action === "finish" &&
						(!required.length || job.revision === revision),
				),
				`Team requires a result from subagent ${owner} for this stage and revision`,
			);
		}
	}
	if (!required.length) return;
	const history = state.history.slice(attempt(state) + 1);
	for (const role of required) {
		// Solo can report multiple roles under lead. Team needs distinct current agents.
		const jobs = new Map();
		for (const event of history) {
			if (event.role === role) jobs.set(event.agent, event);
		}
		const fresh = [...jobs.values()].some((job) => {
			if (team && (job.agent === "lead" || crew.get(job.agent) !== job))
				return false;
			if (job.action !== "finish" || job.revision !== revision) return false;
			// A read-only assignment must review the same files from work to finish.
			const start = history.findLast(
				(event) =>
					event.action === "work" &&
					event.agent === job.agent &&
					event.role === role,
			);
			if (job.eventId) {
				const repeated = history.some(item => item !== start && item.agent === job.agent && item.action === "work");
				if (!start?.eventId || ((repeated || job.launchId) && job.launchId !== start.eventId)) return false;
			}
			if ((state.adaptive || state.recovery) && role === "reviewer") {
				if (!observedReviewer(state, start, job) || job.agent === "lead" || state.history.some(event =>
					event.agent === job.agent && event.role === "implementer")) return false;
				// Never combine an observed lifecycle with unobserved review notes.
				if (state.history.some(event => event.eventId && event.agent) &&
					!(start?.eventId && job.eventId)) return false;
			}
			return start?.revision === revision;
		});
		ensure(
			fresh,
			`Missing result from ${team ? "subagent " : ""}${role} for the current attempt and revision. Use work and finish.`,
		);
	}
}
