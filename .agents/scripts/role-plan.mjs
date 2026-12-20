import {
	attempt,
	currentCrew,
	ensure,
	roleFor,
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
			routes.some((name) => route(name).includes(stage)),
			"Unknown stage",
		);
	console.log("Stage owner", `.codex/agents/${roleFor(stage)}.toml`);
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

export function checkAssignments(state, revision) {
	const required = (state.roles ?? []).filter((role) =>
		applies(role, state.stage, state.route),
	);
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
			return start?.revision === revision;
		});
		ensure(
			fresh,
			`Missing result from ${team ? "subagent " : ""}${role} for the current attempt and revision. Use work and finish.`,
		);
	}
}
