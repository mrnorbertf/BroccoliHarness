import { resolveExtensions } from "./extensions.mjs";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { parse } from "yaml";
import { ensure, read, route, routes } from "./tasks.mjs";

const registry = parse(read(".agents/skill-sources.yaml"));
ensure(registry.version === 1, "Unknown version of skill-sources.yaml");
export const skills = registry.skills;
const uiScopes = ["landing", "visualize"];
const scopes = ["backend", "api", "async", "web", "vite", "ui", "e2e", "ai", "mcp", "search", "analogs", "creative", ...uiScopes];
const stageNames = () => new Set(routes.flatMap(route));
const local = (id) => `.agents/skills/${id}/SKILL.md`;

export function parseScopes(input) {
	const values = [...new Set(input.split(","))];
	const available = [...scopes,...resolveExtensions().scopes];
	if (!values.includes("ui") && values.some((scope) => uiScopes.includes(scope)))
		values.push("ui");
	ensure(
		values.every((s) => available.includes(s)),
		`Scopes: ${available.join(", ")}`,
	);
	return values;
}

export function showSkills(stage, scope) {
	if (!scope?.length) return;
	const ext = resolveExtensions();
	ensure(stageNames().has(stage) || Object.hasOwn(ext.stages,stage), "Unknown stage");
	const extra = Object.values(ext.skills).filter(skill => skill.stages.includes(stage) &&
		skill.scopes.some(s=>scope.includes(s)));
	const matches = Object.entries(skills).filter(
		([, s]) =>
			s.stages.includes(stage) && s.scopes.some((tag) => scope.includes(tag)),
	);
	const ai =
		(scope.includes("ai") || scope.includes("mcp")) &&
		!["deliver", "findings"].includes(stage);
	if (ai) console.log(local("broccoli-ai"));
	if (!matches.length && !ai && !extra.length)
		return console.log("No extra skills for this stage");
	for (const [id] of matches) console.log(local(id));
	for (const skill of extra) console.log(skill.path);
	if (scope.includes("ui")) {
		if (stage === "design" || stage === "findings")
			console.log('UI work requires pass with --ds "guide, tokens, components and states"');
		if (stage === "verify")
			console.log('UI work requires verify with --ds "viewports, keyboard, states and reduced motion"');
	}
}

export function checkSkills({ originals = false } = {}) {
	const stages = stageNames();
	const design = skills["broccoli-tailwind-design-system"];
	ensure(
		design?.scopes.includes("ui") && [...stages].every(stage => stage === "deliver" || design.stages.includes(stage)),
		"broccoli-tailwind-design-system is required at every working stage of UI",
	);
	const sha = /^[a-f0-9]{40}$/;
	for (const dir of readdirSync(".agents/skills", { withFileTypes: true })) {
		if (!dir.isDirectory() || Object.hasOwn(skills, dir.name)) continue;
		const meta = parse(read(local(dir.name)).split("---")[1]);
		ensure(
			!meta?.metadata?.parent,
			`${dir.name}: missing parent in skill-sources.yaml`,
		);
	}
	for (const [id, s] of Object.entries(skills)) {
		const check = (ok, reason) => ensure(ok, `${id}: ${reason}`);
		check(
			/^broccoli-[a-z0-9-]+$/.test(id) && /^[a-z0-9-]+$/.test(s.parent),
			"skill name",
		);
		check(
			/^[\w.-]+\/[\w.-]+$/.test(s.repo) &&
				(s.path === "." || /^(?:\.agents\/)?[\w-]+(?:\/[\w-]+)*$/.test(s.path)),
			"parent URL",
		);
		check(
			sha.test(s.commit) && sha.test(s.tree) && /^[a-f0-9]{64}$/.test(s.sha256),
			"incomplete version pin",
		);
		check(
			s.stages.length && s.stages.every((stage) => stages.has(stage)),
			"unknown stage",
		);
		check(
			s.scopes.length && s.scopes.every((tag) => scopes.includes(tag)),
			"unknown scope",
		);
		const body = read(local(id));
		const meta = parse(body.split("---")[1]);
		check(
			meta.name === id && meta.metadata?.parent === s.parent,
			"parent in metadata",
		);
		const file = s.path === "." ? "SKILL.md" : `${s.path}/SKILL.md`;
		check(
			body.includes(`https://github.com/${s.repo}/blob/${s.commit}/${file})`),
			"parent link",
		);
		check(
			meta.license === s.license &&
				/^[\w-]+\.md$/.test(s.notice) &&
				body.includes(`(../../licenses/${s.notice})`) &&
				read(`.agents/licenses/${s.notice}`).trim(),
			"license",
		);
		if (originals) {
			const bytes = readFileSync(`vendor/skills/${id}.md.orig`);
			check(
				createHash("sha256").update(bytes).digest("hex") === s.sha256,
				"modified snapshot",
			);
			check(
				parse(bytes.toString().split("---")[1]).name === s.parent,
				"name in snapshot",
			);
		}
	}
	return Object.keys(skills).length;
}

if (import.meta.main) {
	try {
		console.log(
			"Verified parent links:",
			checkSkills({ originals: process.argv.includes("--originals") }),
		);
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
