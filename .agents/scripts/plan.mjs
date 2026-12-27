import { includesSkill, matchesSkillScope, resolveExtensions, skillRegistry, uiScopes } from "./extensions.mjs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { realpathSync } from "node:fs";
import { resolve } from "node:path";

import { knownScopes, project, guidance, prefix } from "./guidance.mjs";
import { parseArgs } from "node:util";
import { parse } from "yaml";
import { compactSolo, ensure, projectOwner, projectRoute } from "./tasks.mjs";

const unique = (values) => [...new Set(values)];
const list = (value) => (Array.isArray(value) ? value : value ? value.split(",") : []);
const privatePath = /secret|credential|password|private|\.env|tokens?\./i;

// Rank paths before opening any Markdown. Breadth first keeps top-level guides in budget.
function references({ names, local }, terms, research) {
	const queue = ["docs"];
	const matches = [];
	for (const dir of queue) {
		for (const name of names(dir)) {
			if (!/^[\p{L}\d_ -][\p{L}\d_. -]*$/u.test(name) || privatePath.test(name)) continue;
			const path = dir + "/" + name;
			if (!/\.md$/i.test(name)) {
				if (queue.length < 24 && dir.split("/").length < 3 && local(path, true)) queue.push(path);
				continue;
			}
			const words = path
				.toLowerCase()
				.slice(5, -3)
				.split(/[^\p{L}\d]+/u);
			const score =
				terms.filter((term) => term !== "research" && words.includes(term)).length * 4 +
				(research && /^docs\/(engineering\/)?[\w-]*research\.md$/i.test(path) ? 1 : 0);
			if (score) matches.push({ path, score: score + Number(/^readme\.md$/i.test(name)) });
		}
	}
	return matches.sort((a, b) => b.score - a.score).slice(0, 8);
}

const entries = new WeakMap();

// A caller explicitly opts in for one trusted checkout. Never run Git in an input-selected directory.
export function knowledgeIndex(root = process.cwd()) {
	const handle = Object.freeze(Object.defineProperty({}, "entry", { get: () => entries.get(handle).entry }));
	try {
		entries.set(handle, { root: resolve(root), cwd: realpathSync(root) });
	} catch {
		// A missing checkout cannot become trusted later.
		entries.set(handle, {});
	}
	return handle;
}

function registryKey({ root, cwd }, scopes, text) {
	try {
		if (realpathSync(root) !== cwd) return;
		const [top, revision] = execFileSync("git", ["rev-parse", "--show-toplevel", "--verify", "HEAD^{commit}"], {
			cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
			env: { PATH: process.env.PATH, GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: "/dev/null" },
		}).trimEnd().split("\n");
		if (top === cwd && /^(?:[a-f0-9]{40}|[a-f0-9]{64})$/.test(revision))
			return createHash("sha256").update(JSON.stringify([cwd, revision, scopes, text])).digest("hex");
	} catch {
		// No trustworthy revision. Use normal discovery.
	}
}

// Unknown skills still work through discovery. Only retain identifiers shipped with the trial.
const allowedIds = new Set([
	"rust-patterns", "rust-async-patterns", "axum-development", "rust-testing", "typescript-patterns",
	"vite-patterns", "vercel-react-best-practices", "tailwind-design-system", "vercel-composition-patterns",
	"better-accessibility", "react-testing", "playwright-expert", "antialgorithm", "scrolltide",
	"visualize", "agent-reach", "rea",
	"frontend-design", "web-design-guidelines", "ui-ux-pro-max", "bencium-ux-designer",
	"accesslint", "react-native-skills",
].map(name => "broccoli-" + name));
const allowedStages = "discovery requirements diagnose baseline design implement verify deliver collect compare findings".split(" ");
function scopedRegistry(read, scopes, root, index) {
	const state = entries.get(index);
	const previous = state?.entry;
	if (state) state.entry = undefined;
	const text = read(".agents/skill-sources.yaml");
	const key = state && text && resolve(root) === state.root && registryKey(state, scopes, text);
	if (key && previous?.key === key) {
		state.entry = previous;
		return previous.registry;
	}
	const registry = text ? skillRegistry(text) : { skills: {} };
	if (!key) return registry;
	const eligible = {};
	for (const [id, skill] of Object.entries(registry.skills)) {
		if (!allowedIds.has(id) ||
			!Array.isArray(skill?.scopes) || !skill.scopes.every(s => knownScopes.includes(s)) ||
			!Array.isArray(skill.stages) || !skill.stages.every(s => allowedStages.includes(s))) return registry;
		if (matchesSkillScope(id, skill, scopes))
			eligible[id] = Object.freeze({ stages: Object.freeze(skill.stages) });
	}
	const indexed = Object.freeze({
		skills: Object.freeze(eligible),
		selection: registry.selection && Object.freeze(registry.selection),
	});
	state.entry = Object.freeze({ key, registry: indexed });
	return indexed;
}

function knowledge(projectFiles, scopes, stages, files, goal, gates, root, index, ext) {
	const { read, names, local } = projectFiles;
	const registry = scopedRegistry(read, scopes, root, index);
	const registered = registry.skills;
	const scoped = entries.get(index)?.entry;
	const ids = Object.keys(registered).filter(
		(id) =>
			/^broccoli-[a-z0-9-]+$/.test(id) &&
			(scoped || matchesSkillScope(id, registered[id], scopes)) &&
			registered[id].stages.some((s) => stages.includes(s)),
	);
	if (includesSkill(registry, "broccoli-ai") && scopes.some((s) => ["ai", "mcp"].includes(s)))
		ids.unshift("broccoli-ai");
	const skills = unique(ids)
		.map((id) => `.agents/skills/${id}/SKILL.md`)
		.filter((path) => local(path));
	const stageSkills = Object.fromEntries(
		stages.map((stage) => [
			stage,
			skills.filter((path) => {
				const id = path.split("/")[2];
				return id === "broccoli-ai"
					? !["deliver", "findings"].includes(stage)
					: registered[id].stages.includes(stage);
			}),
		]),
	);
	for (const skill of Object.values(ext.skills)) {
		if (!skill.scopes.some(s => scopes.includes(s))) continue;
		for (const stage of stages) if (skill.stages.includes(stage)) {
			stageSkills[stage].push(skill.path);
			if (!skills.includes(skill.path)) skills.push(skill.path);
		}
	}
	const terms = unique([...scopes, ...(goal.toLowerCase().match(/[\p{L}\d]{4,}/gu) ?? [])]).slice(0, 24);
	const relevant = (text) => terms.some((term) => text.toLowerCase().includes(term));
	const sources = [];
	function add(path, body) {
		if (sources.length >= 10 || privatePath.test(path)) return;
		body ??= read(path);
		if (/-----BEGIN .*PRIVATE KEY|(?:password|secret|api[_-]?key|token)\s*[:=]|bearer\s+\S+/i.test(body))
			return;
		if (!body || sources.some((s) => s.path === path)) return;
		const lines = body
			.split("\n")
			.map((line) => line.trim())
			.filter(line => line && !line.startsWith(prefix));
		const excerpt = (lines.find(relevant) ?? lines[0])?.slice(0, 240);
		if (excerpt) sources.push({ path, excerpt });
	}
	sources.push(...guidance(projectFiles, scopes, 16, registry).slice(0, 4));
	for (const path of ext.knowledge) add(path);
	if (scopes.includes("ui")) {
		if (files.some((f) => f.startsWith(".agents/dashboard/"))) add(".agents/dashboard/DESIGN.md");
		add("DESIGN.md");
		add("docs/design-system.md");
		add("docs/design-reference.md");
	}
	for (const file of files.slice(0, 6)) {
		if (!/^(?:[\p{L}\d_ -]+\/|\.agents\/)*[\p{L}\d_.-]+\.(?:jsx?|tsx?|mjs|rs|css|html|md|sql)$/u.test(file))
			continue;
		const dir = file.slice(0, file.lastIndexOf("/") + 1);
		if (dir) add(dir + "AGENTS.md");
		add(file);
	}
	if (
		stages.includes("design") &&
		gates.some((g) => ["contract", "permissions", "concurrency", "release", "reviewer"].includes(g))
	)
		add("docs/architecture.md");
	if (gates.includes("release")) add("docs/operations.md");
	for (const { path } of references(projectFiles, terms, gates.includes("research"))) add(path);
	for (const dir of skills.map((s) => s.replace("SKILL.md", "references")))
		for (const name of names(dir))
			if (/^[\p{L}\d_.-]+\.md$/u.test(name) && relevant(name)) add(dir + "/" + name);
	return { skills, stageSkills, sources };
}

// Normalize Russian task vocabulary for the same routing rules as English.
const letters = "a b v g d e zh z i y k l m n o p r s t u f kh ts ch sh shch - y - e yu ya".split(" ");
function normalize(text) {
	return text
		.toLowerCase()
		.replace(/\u0451/g, "e")
		.replace(/[\u0430-\u044f]/g, (c) => letters[c.charCodeAt(0) - 0x430]);
}

const signals = {
	backend: /\.rs\b|\brust\b|backend|bekend/,
	api: /\bapi\b|openapi|axum|endpoint/,
	async: /async|tokio|concurr|parallel/,
	web: /\.[cm]?[jt]sx?\b|\bweb\b|react|java ?script|type ?script|frontend/,
	ui: /\.[jt]sx\b|\.css\b|\.html\b|\bui\b|home ?page|glavn\w* stranits|layout|button|accessibility|interfeys|knopk|verstk/,
	mcp: /\bmcp\b/,
	ai: /\b(ai|llm|rag)\b/,
	e2e: /playwright|\be2e\b/,
	vite: /\bvite\b/,
};

const nativeFile = /(?:^|\/)(?:ios|android|native|react-native|expo)\/|(?:^|\/)apps\/mobile\/|\.(?:native|ios|android)\.[cm]?[jt]sx?$|\.(?:swift|kt|kts|m|mm)$|(?:^|\/)expo(?:\.config)?\.[cm]?[jt]s$/i;
const nativeGoal = /\b(?:react[ -]native|expo|native (?:ui|app|screen))\b/i;
const interfaceGoal = /\b(?:ui|ux|screens?|navigation|layouts?|buttons?|forms?|accessibility|interfaces?|design system)\b/i;
const interfaceFile = /\.[jt]sx$|(?:^|\/)(?:components|screens|views|layouts|navigation)\/|(?:View|Screen|Activity|Fragment)\.(?:swift|kt|m|mm)$/;
const webSurface = /\b(?:web|browser|vite|next[ .-]?js|react[ -]dom)\b|\.(?:html|css|scss)$/i;

function chooseRoute(text) {
	if (/research|investigate|compare|issled|izuchi|sravni|razberis-/.test(text)) return "research";
	if (/\b(fix|bug|regression|restore|broken|crash)\b|isprav|pochini|oshibk/.test(text)) return "bugfix";
	if (/refactor|simplif|optimi|improve|performance|refaktor|uprosti|optimiz|uskor/.test(text))
		return "improvement";
	return "feature";
}

export function planningModelForStage(model, stage) {
	return stage === "diagnose" || stage === "design" ? model : undefined;
}

function assignments(input, plan, owners, read, ext) {
	const { mode, size, stages, roles, risk, reasons, blockers, planningModel } = plan;
	const models = input.models === undefined ? null : list(input.models);
	const agents = [];
	const limit = Number(input.maxAgents ?? 8);
	ensure(Number.isInteger(limit) && limit >= 0, "Invalid agent limit");
	if (mode === "team" && limit < 2) blockers.push("Team needs a specialist slot.");
	if (mode === "auto" && limit < 2) reasons.push("Lead covers work within the agent limit.");
	function assign(role, stage) {
		const config = read(ext.roles[role]?.path ?? `.codex/agents/${role}.toml`);
		const elevated = risk === "high" || input.failures > 0;
		const routine = risk === "low" && role === "lead";
		const preferred =
			routine && !elevated
				? "gpt-6.2-sol"
				: elevated
					? "gpt-6.3-astra"
					: (config.match(/^model\s*=\s*"([^"]+)"/m)?.[1] ?? "gpt-6.2-sol");
		const scopedModel = role === "lead" ? undefined : planningModel?.[stage];
		let model = scopedModel ?? input.model ?? preferred;
		if (!scopedModel && models && !models.includes(model)) {
			if (input.model || !models.length) blockers.push("Requested model unavailable.");
			else {
				model = models.includes("gpt-6.2-sol") ? "gpt-6.2-sol" : models[0];
				reasons.push(`${preferred} unavailable, confirm ${model} with the client.`);
			}
		}
		const effort =
			input.effort ??
			(elevated
				? "high"
				: routine
					? "medium"
					: (config.match(/^model_reasoning_effort\s*=\s*"([^"]+)"/m)?.[1] ?? "medium"));
		agents.push({ role, stage, model, effort });
	}
	assign("lead", stages[0]);
	for (const stage of stages) {
		const owner = owners.get(stage);
		if (
			owner !== "lead" &&
			(mode === "team" ||
				(mode === "auto" &&
					size !== "small" &&
					limit >= 2 &&
					(agents.length === 1 || (size === "large" && stage === "verify"))))
		)
			assign(owner, stage);
	}
	for (const role of roles) {
		const target = {
			explorer: ["collect", "discovery", "diagnose"],
			contract: ["verify", "compare"],
			reviewer: ["verify"],
			release: ["deliver"],
		}[role];
		const stage = target.find((s) => stages.includes(s));
		if (!stage) blockers.push(`Role ${role} unavailable on this route.`);
		else if (role === "reviewer" || (mode !== "solo" && limit >= 2)) assign(role, stage);
	}
	if (roles.includes("reviewer") && (mode === "solo" || limit < 2))
		reasons.push("Arrange independent external review before verification.");
	return agents;
}

export function plan(input, index) {
	try {
		return buildPlan(input, index);
	} catch (error) {
		const state = entries.get(index);
		if (state) state.entry = undefined;
		throw error;
	}
}

function buildPlan(input, index) {
	const { route, mode, size, reason, source, ...constraints } = input;
	ensure(source === undefined || ["agent", "owner"].includes(source), "Expected --source agent or owner");
	ensure(reason === undefined || (typeof reason === "string" && reason.trim()), "Expected an explanation");
	const explicit = route !== undefined || mode !== undefined || size !== undefined;
	const proposed = select(constraints, explicit, index);
	const recommendation = {
		route: proposed.route, mode: proposed.mode, size: proposed.size,
		risk: proposed.risk, gates: proposed.gates, reasons: proposed.reasons,
	};
	const overrides = Object.entries({ route, mode, size }).filter(
		([key, value]) => value !== undefined && value !== recommendation[key],
	);
	ensure(source !== "agent" || !overrides.length || reason?.trim(),
		"Explain the agent's departure from the recommendation with --reason");
	const deviations = overrides.map(([key, value]) =>
		`${source ?? "Explicit"} --${key} ${value} (recommended ${recommendation[key]})${reason ? ": " + reason : ""}`,
	);
	const selected = explicit ? select(input, false, index) : proposed;
	return { ...selected, recommendation, deviations };
}

function select(input, summaryOnly = false, index) {
	const goal = input.goal?.trim();
	ensure(goal, "Expected a goal");
	const projectFiles = project(input.root ?? process.cwd());
	ensure(
		input.files === undefined || typeof input.files === "string" || Array.isArray(input.files),
		"Invalid files",
	);
	const files = list(input.files);
	ensure(
		input.files !== "" && files.every((file) => typeof file === "string" && file.trim()),
		"Invalid files",
	);
	// Split common code identifiers before matching whole words such as auth and API.
	const text = normalize(
		[goal, ...files]
			.join(" ")
			.replace(/_/g, " ")
			.replace(/([a-z])([A-Z])/g, "$1 $2"),
	);
	const explicit = list(input.scopes ?? input.scope);
	const nativeFiles = files.filter(file => nativeFile.test(file));
	const nativePlatform = nativeGoal.test(goal) || nativeFiles.length > 0;
	const nativeUI = explicit.includes("ui") || interfaceGoal.test(goal) ||
		nativeFiles.some(file => interfaceFile.test(file)) ||
		(nativeGoal.test(goal) && files.some(file => interfaceFile.test(file) && !webSurface.test(file)));
	const native = explicit.includes("native") || (nativePlatform && nativeUI);
	const web = explicit.includes("web") || webSurface.test(goal) ||
		files.some(file => !nativeFile.test(file) && webSurface.test(file));
	const jsOnly = signals.web.test(text) && !/\.rs\b|\brust\b|tokio|axum/.test(text);
	const ext = resolveExtensions(input.root ?? process.cwd());
	const requested = input.workflow;
	ensure(!requested || Object.hasOwn(ext.workflows, requested), "Unknown project workflow: " + requested);
	const route = input.route ?? ext.workflows[requested]?.extends ?? chooseRoute(normalize(goal));
	ensure(!requested || ext.workflows[requested].extends === route, "Conflicting base route and workflow");
	const owners = new Map();
	let full = summaryOnly && !projectFiles.local(`.agents/workflows/${route}.yaml`) ? [] : projectRoute(route, projectFiles.read, (stage) =>
		owners.set(stage, projectOwner(stage, projectFiles.read, projectFiles.local)),
	);
	const research = route === "research" && /izuchi|sravni|analog|compare|alternative|competitor/.test(text);
	const scopes = unique([
		...(research ? ["analogs"] : []),
		...explicit,
		...(native ? ["native"] : []),
		...Object.keys(signals).filter(
			(key) => (key === "web" && native ? web : signals[key].test(text)) &&
				!(jsOnly && ["backend", "async"].includes(key)),
		),
	]);
	if (scopes.some(s => uiScopes.includes(s)) && !scopes.includes("ui")) scopes.push("ui");
	ensure(
		scopes.every((s) => knownScopes.includes(s) || ext.scopes.includes(s)),
		"Invalid scope",
	);
	const matches = input.autoWorkflow === false ? [] : Object.keys(ext.workflows).filter(id => {
		const variant = ext.workflows[id];
		return variant.extends === route && variant.scopes.length &&
			variant.scopes.every(tag => scopes.includes(tag));
	});
	ensure(requested || matches.length <= 1, "Multiple matching workflows. Select --workflow explicitly.");
	const workflow = requested ?? matches[0];
	if (workflow) {
		const variant = ext.workflows[workflow];
		full = variant.stages;
		for (const tag of variant.scopes) if (!scopes.includes(tag)) scopes.push(tag);
		if (scopes.some(s => uiScopes.includes(s)) && !scopes.includes("ui")) scopes.push("ui");
		for (const stage of full) if (ext.stages[stage]) owners.set(stage, ext.stages[stage].owner);
	}
	const permissions =
		/\bauth(?:z|n|oriza\w*|entication)?\b|permission|access[ _-]?(control|rules?|rights?|policy|check)|\baccess\b|\b(acl|rbac|abac)\b|owner[- ]scoped|security|prava|prav dostup|dostup|avtorizats/.test(
			text,
		);
	const concurrency =
		/concurr|race condition|parallel write|idempoten|lost update|konkurent|odnovremenn|gonk|povtorn.*zapis/.test(
			text,
		);
	const release = route !== "research" && /migrat|release|deploy|rollback|migrats|reliz/.test(text);
	const contract = scopes.includes("api") || scopes.includes("mcp") || /schema|contract|kontrakt/.test(text);
	const dangerous =
		permissions ||
		concurrency ||
		release ||
		/payment|data loss|delete data|billing|platezh|udaleni.*dann/.test(text);
	const broad = files.length >= 8 || /cross.module|multi.service|across .*modules|neskol-k.*modul/.test(text);
	const small = files.length === 1 || /typo|spelling|rename|readme|opechatk|pereimen/.test(text);
	const size = input.size ?? (dangerous || broad ? "large" : small && !contract ? "small" : "medium");
	const risk =
		dangerous || broad || size === "large" ? "high" : contract || size === "medium" ? "medium" : "low";
	const mode =
		input.mode ??
		(Number(input.maxAgents) <= 1 || risk === "low" ? "solo" : risk === "high" ? "team" : "auto");
	ensure(
		["small", "medium", "large"].includes(size) && ["solo", "auto", "team"].includes(mode),
		"Invalid mode or size",
	);
	const roles = new Set(list(input.roles));
	if (contract) roles.add("contract");
	if (risk === "high" && route !== "research") roles.add("reviewer");
	if (release) roles.add("release");
	ensure(
		[...roles].every((role) => ["reviewer", "release", "contract", "explorer"].includes(role)),
		"Invalid role",
	);
	const gates = [route === "research" ? "research" : "behavior", ...roles];
	if (permissions) gates.push("permissions");
	if (concurrency) gates.push("concurrency");
	if (scopes.includes("ui")) gates.push("ui");
	const compact = full.length > 0 && compactSolo({ route, workflow, mode, size, scope: scopes, roles: [...roles] }, full);
	const stages = compact ? full.slice(full.indexOf("implement")) : full;
	const reasons = [
		input.route ? "Explicit route." : `Goal suggests ${route}.`,
		input.mode ? "Explicit mode." : `${risk} risk, ${size} task, ${mode} mode.`,
	];
	if (Number(input.maxAgents) <= 1) reasons.push("Client capacity allows only the lead.");
	if (dangerous || broad || contract)
		reasons.push(`Risk signals include ${[...gates.slice(1), ...(broad ? ["broad scope"] : [])].join(", ") || "sensitive operation"}.`);
	else if (small) reasons.push("Single file or local wording change.");
	else reasons.push("Default medium scope.");
	if (compact) reasons.push("Fold planning into the local implementation.");
	if (summaryOnly) return { route, mode, size, risk, gates, reasons };
	const blockers = [];
	const canonical = (path) => path.replace(/^\.\//, "").replace(/\/+$/, "");
	const active = list(input.activeFiles).map(canonical);
	if (input.id)
		for (const name of projectFiles.names(".work")) {
			if (!/^[a-z][a-z0-9-]{0,62}\.yaml$/.test(name) || name === input.id + ".yaml") continue;
			try {
				const task = parse(projectFiles.read(".work/" + name), { maxAliasCount: 0 });
				const claimed = task?.adaptive?.inputs?.files;
				if (task?.status === "active" && Array.isArray(claimed))
					for (const path of claimed) if (typeof path === "string") active.push(canonical(path));
			} catch {
				/* Other versions of a checkpoint cannot provide ownership hints. */
			}
		}
	for (const path of files.map(canonical))
		if (
			active.some((other) => path === other || path.startsWith(other + "/") || other.startsWith(path + "/"))
		)
			blockers.push(`Coordinate overlapping edits to ${path}.`);
	const result = { route, ...(workflow && { workflow, extensionDigest:ext.digest }), mode, size, scopes, roles: [...roles], stages, risk, gates, reasons, blockers };
	if (input.planningModel !== undefined) {
		ensure(typeof input.planningModel === "string" && input.planningModel.trim(), "Expected a planning model");
		if (input.models !== undefined && !list(input.models).includes(input.planningModel))
			blockers.push("Requested planning model unavailable.");
		const planningStages = stages.filter(stage => planningModelForStage(input.planningModel, stage));
		if (planningStages.length)
			result.planningModel = Object.fromEntries(planningStages.map(stage => [stage, input.planningModel]));
	}
	const agents = assignments(input, result, owners, projectFiles.read, ext);
	return {
		...result,
		agents,
		reasons: unique(reasons),
		blockers: unique(blockers),
		// API still requires a compatibility check for JS clients. Its registry skills target Rust servers.
		...knowledge(
			projectFiles,
			jsOnly && !explicit.includes("api") ? scopes.filter((s) => s !== "api") : scopes,
			stages,
			files,
			goal,
			gates,
			input.root ?? process.cwd(), index, ext,
		),
	};
}

if (import.meta.main) {
	const keys = [
		"id",
		"route",
		"workflow",
		"mode",
		"size",
		"files",
		"scope",
		"roles",
		"model",
		"planning-model",
		"effort",
		"models",
		"reason",
		"source",
		"max-agents",
		"active-files",
		"failures",
	];
	const { values, positionals } = parseArgs({
		allowPositionals: true,
		options: Object.fromEntries(keys.map((k) => [k, { type: "string" }])),
	});
	ensure(positionals.length === 1, "Expected a quoted task goal");
	console.log(
		JSON.stringify(
			plan({
				...values,
				goal: positionals[0],
				maxAgents: values["max-agents"],
				activeFiles: values["active-files"],
				planningModel: values["planning-model"],
			}),
			null,
			2,
		),
	);
}
