import { createHash } from "node:crypto";
import { lstatSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { parse as toml } from "smol-toml";
import { parse } from "yaml";

export const coreScopes = "backend api async web native vite ui e2e ai mcp search analogs creative landing visualize".split(" ");
export const uiScopes = ["native", "landing", "visualize"];

export function skillRegistry(body) {
	const registry = yaml(body);
	check(registry?.version === 1 && registry.skills &&
		typeof registry.skills === "object" && !Array.isArray(registry.skills), "Invalid skill-sources.yaml");
	if (Object.hasOwn(registry, "selection")) {
		list(registry.selection, id => typeof id === "string" && /^broccoli-[a-z0-9-]+$/.test(id),
			".agents/skill-sources.yaml.selection");
		check(Object.keys(registry.skills).every(id => registry.selection.includes(id)),
			"Skill registry contains entries outside the installed selection");
	}
	return registry;
}

export function includesSkill(registry, id) {
	return registry.selection === undefined || registry.selection.includes(id);
}

export function matchesSkillScope(id, skill, scopes) {
	return (id !== "broccoli-web-design-guidelines" || !scopes.includes("native") ||
		scopes.includes("web")) && skill.scopes.some(scope => scopes.includes(scope));
}
export const milestones = {
	feature: ["discovery", "requirements", "design", "implement", "verify", "deliver"],
	improvement: ["discovery", "baseline", "design", "implement", "verify", "deliver"],
	bugfix: ["diagnose", "design", "implement", "verify", "deliver"],
	research: ["discovery", "collect", "compare", "findings"],
};
const coreRoles = "lead analyst architect implementer qa explorer reviewer contract release".split(" ");
const coreStages = Object.values(milestones).flat();
const slug = /^[a-z][a-z0-9-]{0,62}$/;
const simple = /^[a-z]{1,63}$/;
const valid = (id, pattern = slug) => typeof id === "string" && pattern.test(id) && !Object.hasOwn(Object.prototype, id);
const text = s => typeof s === "string" && s.trim();
const yaml = body => parse(body, { maxAliasCount: 0 });

function check(value, message) {
	if (!value) throw new Error(message);
}
function fields(value, keys, path) {
	check(value && typeof value === "object" && !Array.isArray(value), "Expected an object in " + path);
	for (const key of Object.keys(value)) check(keys.includes(key), "Unknown field " + path + "." + key);
}
function list(values, predicate, path) {
	check(Array.isArray(values) && values.every(predicate) && new Set(values).size === values.length,
		"Expected a list of distinct supported names in " + path);
	return values;
}

// Only load named data files. Reject links at every path segment, including optional directories.
function inputs(root) {
	const hash = createHash("sha256");
	let bytes = 0;
	function local(path, directory) {
		let full = root;
		const parts = path.split("/");
		for (const [i, part] of parts.entries()) {
			check(part && ![".", ".."].includes(part) && !/[\\:\x00-\x1f]/.test(part), "Unsafe path " + path);
			full = join(full, part);
			const stat = lstatSync(full, { throwIfNoEntry: false });
			if (!stat) return;
			const dir = directory || i < parts.length - 1;
			check(dir ? stat.isDirectory() : stat.isFile() && stat.nlink === 1 && stat.size <= 262144,
				"Unsafe, linked or oversized extension path " + path);
		}
		return full;
	}
	function read(path, optional = false) {
		const file = local(path, false);
		if (!file && optional) return;
		check(file, "Missing extension input " + path);
		const body = readFileSync(file, "utf8");
		bytes += Buffer.byteLength(body);
		check(bytes <= 4 * 1024 * 1024, "Extension inputs exceed 4 MiB");
		hash.update(JSON.stringify([path, body]));
		return body;
	}
	function names(path) {
		const dir = local(path, true);
		if (!dir) return [];
		const names = readdirSync(dir).filter(name => !name.startsWith(".")).sort();
		check(names.length <= 256, "Too many entries in " + path);
		return names;
	}
	return { read, names, directory: path => !!local(path, true), digest: () => hash.digest("hex") };
}

function policy(body, workflows, source) {
	fields(body, ["version", "weights"], source);
	check(Number.isSafeInteger(body.version) && body.version > 0, "Invalid strategy version in " + source);
	const weights = body.weights;
	const risks = ["low", "medium", "high"];
	const bases = [...Object.keys(milestones), ...Object.keys(workflows)];
	fields(weights, [...risks, ...bases.flatMap(base => risks.map(r => base + "." + r))], source);
	for (const [key, row] of Object.entries(weights)) {
		fields(row, ["solo", "double", "team"], source + "." + key);
		const name = key.split(".")[0];
		const research = name === "research" || workflows[name]?.extends === "research";
		check(Object.values(row).every(n => Number.isFinite(n) && n >= 0) &&
			Object.entries(row).some(([k, n]) => n > 0 && !(research && k === "double")),
			"Invalid strategy weights in " + source + " for " + key);
	}
	return body;
}

function expand(files, path, spec, projectScopes, stages) {
	fields(spec, ["id", "extends", "scopes", "stages"], path);
	check(valid(spec.extends) && Object.hasOwn(milestones, spec.extends), "Unknown workflow base in " + path);
	const required = milestones[spec.extends];
	const source = files.read(".agents/workflows/" + spec.extends + ".yaml", true);
	const base = source === undefined ? required : yaml(source)?.stages;
	const expanded = [...list(base, name => valid(name, simple), path)];
	check(expanded.filter(s => required.includes(s)).join() === required.join() &&
		expanded[0] === required[0] && expanded.at(-1) === required.at(-1) &&
		(spec.extends === "research" || expanded.at(-2) === "verify"), "Invalid base milestones in " + path);
	const additions = spec.stages === undefined ? [] : spec.stages;
	check(Array.isArray(additions), "Expected stage insertions in " + path);
	const tails = new Map();
	for (const entry of additions) {
		fields(entry, ["insert", "after"], path);
		const { insert, after } = entry;
		const index = expanded.indexOf(tails.get(after) ?? after);
		check(valid(insert, simple) && Object.hasOwn(stages, insert) && !expanded.includes(insert), "Unknown or repeated insertion in " + path);
		check(valid(after, simple) && index >= 0 && index < expanded.length - 1 && after !== "verify", "Invalid stage anchor in " + path);
		expanded.splice(index + 1, 0, insert);
		tails.set(after, insert);
	}
	const scopes = list(spec.scopes === undefined ? [] : spec.scopes, s => projectScopes.includes(s), path);
	return { extends: spec.extends, stages: expanded, scopes };
}

// Local launch limits never participate in a shared checkpoint or change grants.
export function localPreferences(root = process.cwd()) {
	const path = ".broccoli.local/config.yaml";
	const body = inputs(root).read(path, true);
	if (body === undefined) return {};
	const prefs = yaml(body);
	fields(prefs, ["version", "budget"], path);
	check(prefs.version === 1, "Expected local preferences version 1");
	if (prefs.budget !== undefined)
		check(Number.isSafeInteger(prefs.budget) && prefs.budget >= 1 && prefs.budget <= 64,
			"Local budget must be an integer from 1 to 64");
	return prefs;
}

export function resolveExtensions(root = process.cwd()) {
	const files = inputs(root);
	const workflows = {}, stages = {}, roles = {}, skills = {};
	const base = files.read(".agents/strategies.json", true);
	const strategies = base === undefined ? { version: 1, weights: {} } : policy(JSON.parse(base), workflows, ".agents/strategies.json");
	if (!files.directory(".broccoli"))
		return { workflows, stages, roles, skills, scopes: [], knowledge: [], profile: undefined, strategies, digest: files.digest() };
	const raw = files.read(".broccoli/config.yaml", true);
	const config = raw === undefined ? { version: 1 } : yaml(raw);
	fields(config, ["version", "scopes", "knowledge", "profile"], ".broccoli/config.yaml");
	check(config.version === 1, "Expected extension config version 1");
	const scopes = list(config.scopes === undefined ? [] : config.scopes,
		id => valid(id) && !coreScopes.includes(id), "config.scopes");
	const allScopes = [...coreScopes, ...scopes];
	const knowledge = list(config.knowledge === undefined ? [] : config.knowledge,
		path => typeof path === "string" && /^knowledge\/(?:[\w-]+\/)*[\w-]+\.md$/.test(path), "config.knowledge")
		.map(path => ".broccoli/" + path);
	for (const path of knowledge) check(text(files.read(path)), "Empty knowledge file " + path);
	let profile;
	if (config.profile !== undefined) {
		check(typeof config.profile === "string" && /^[\w-]+\.yaml$/.test(config.profile) && !["config.yaml", "strategies.yaml"].includes(config.profile), "Invalid config.profile");
		profile = ".broccoli/" + config.profile;
		check(text(files.read(profile)), "Empty project profile");
	}
	files.read(".broccoli/checks.json", true);

	const installedRoles = files.names(".codex/agents");
	const installedStages = files.names(".agents/stages");
	for (const filename of files.names(".broccoli/roles")) {
		const path = ".broccoli/roles/" + filename;
		const id = filename.slice(0, -5);
		check(filename.endsWith(".toml") && valid(id, simple) && !coreRoles.includes(id) && !installedRoles.includes(filename), "Invalid or reserved role " + path);
		const role = toml(files.read(path));
		fields(role, ["name", "description", "developer_instructions", "sandbox_mode"], path);
		check(role.name === id && text(role.description) && text(role.developer_instructions) && role.sandbox_mode === "read-only",
			"Expected a named read-only role with instructions in " + path);
		roles[id] = { path };
	}
	for (const id of files.names(".broccoli/stages")) {
		check(valid(id, simple) && !coreStages.includes(id) && !installedStages.includes(id), "Invalid or reserved stage " + id);
		const path = ".broccoli/stages/" + id + "/CONTEXT.md";
		const link = files.read(path).match(/\[[^\]\n]+\]\(([^)\n]+\.toml)\)/)?.[1];
		const owner = link?.match(/\/([a-z]+)\.toml$/)?.[1];
		const core = coreRoles.includes(owner) || installedRoles.includes(owner + ".toml");
		const target = core ? ".codex/agents/" + owner + ".toml" : roles[owner]?.path;
		const relative = core ? "../../../" + target : "../../roles/" + owner + ".toml";
		check(target && (link === target || link === relative), "Missing or invalid stage owner in " + path);
		if (core && installedRoles.length) files.read(target);
		stages[id] = { owner, path };
	}
	const installedWorkflows = files.names(".agents/workflows");
	for (const filename of files.names(".broccoli/workflows")) {
		const path = ".broccoli/workflows/" + filename;
		const id = filename.slice(0, -5);
		check(filename.endsWith(".yaml") && valid(id) && !Object.hasOwn(milestones, id) && id !== "adaptive" && !installedWorkflows.includes(filename), "Invalid or reserved workflow " + path);
		const spec = yaml(files.read(path));
		check(spec?.id === id, "Expected matching workflow ID in " + path);
		workflows[id] = expand(files, path, spec, allScopes, stages);
	}
	const installedSkills = files.names(".agents/skills");
	for (const id of files.names(".broccoli/skills")) {
		check(valid(id) && !id.startsWith("broccoli-") && !installedSkills.includes(id), "Invalid or reserved skill " + id);
		const path = ".broccoli/skills/" + id + "/SKILL.md";
		const match = files.read(path).match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]+)$/);
		check(match && text(match[2]), "Missing skill front matter or instructions in " + path);
		const skill = yaml(match[1]);
		fields(skill, ["name", "description", "stages", "scopes"], path);
		check(skill.name === id && text(skill.description), "Missing skill name or description in " + path);
		list(skill.scopes, s => allScopes.includes(s), path + ".scopes");
		list(skill.stages, s => valid(s, simple) && (coreStages.includes(s) || installedStages.includes(s) || Object.hasOwn(stages, s)), path + ".stages");
		check(skill.scopes.length && skill.stages.length, "Empty skill selectors in " + path);
		skills[id] = { path, scopes: skill.scopes, stages: skill.stages };
	}

	const overrides = files.read(".broccoli/strategies.yaml", true);
	if (overrides !== undefined) {
		const project = policy(yaml(overrides), workflows, ".broccoli/strategies.yaml");
		strategies.version = project.version;
		Object.assign(strategies.weights, project.weights);
	}
	return { workflows, stages, roles, skills, scopes, knowledge, profile, strategies, digest: files.digest() };
}
