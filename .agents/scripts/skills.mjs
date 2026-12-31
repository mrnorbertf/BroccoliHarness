import { uiInstructions } from "./ui-review.mjs";
import { coreScopes, includesSkill, matchesSkillScope, resolveExtensions, skillRegistry, uiScopes } from "./extensions.mjs";
import { createHash } from "node:crypto";
import { existsSync, lstatSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { parse } from "yaml";
import { resolve } from "node:path";
import { ensure, read, route, routes } from "./tasks.mjs";

const registry = skillRegistry(read(".agents/skill-sources.yaml"));
export const skills = registry.skills;
const stageNames = () => new Set(routes.flatMap(route));
const local = (id) => `.agents/skills/${id}/SKILL.md`;

export function parseScopes(input) {
	const values = [...new Set(input.split(","))];
	const available = [...coreScopes, ...resolveExtensions().scopes];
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
	if (!scope.includes("ui") && scope.some(tag => uiScopes.includes(tag))) scope = [...scope, "ui"];
	const ext = resolveExtensions();
	ensure(stageNames().has(stage) || Object.hasOwn(ext.stages,stage), "Unknown stage");
	const extra = Object.values(ext.skills).filter(skill => skill.stages.includes(stage) &&
		skill.scopes.some(s=>scope.includes(s)));
	const matches = Object.entries(skills).filter(
		([id, s]) =>
			s.stages.includes(stage) && matchesSkillScope(id, s, scope),
	);
	const ai = includesSkill(registry, "broccoli-ai") &&
		(scope.includes("ai") || scope.includes("mcp")) &&
		!["deliver", "findings"].includes(stage);
	if (ai) console.log(local("broccoli-ai"));
	if (!matches.length && !ai && !extra.length)
		console.log("No extra skills for this stage");
	for (const [id] of matches) console.log(local(id));
	for (const skill of extra) console.log(skill.path);
	if (scope.includes("ui")) {
		if (matches.length || ai || extra.length)
			console.log("Read the routed UI skills in full and apply them to the affected surfaces.");
		if (["design", "findings", "verify"].includes(stage)) console.log(uiInstructions(stage));
	}
}

function verifySkillPackage(id, source, body, check) {
	const root = realpathSync(".");
	const fileBytes = (name) => {
		const path = resolve(root, ".agents/skills", id, name);
		check(existsSync(path) && realpathSync(path) === path && lstatSync(path).isFile(),
			"missing or unsafe packaged file " + name);
		return readFileSync(path);
	};
	const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
	const manifestBytes = fileBytes("manifest.json");
	check(digest(manifestBytes) === source.package, "skill package manifest digest");
	const manifest = JSON.parse(manifestBytes);
	const prefix = source.path === "." ? "" : source.path + "/";
	check(fileBytes("BROCCOLI.md").toString().includes("https://github.com/"+source.repo+"/blob/"+source.commit+"/"+prefix+"SKILL.md)"), "broken parent link");
	check(digest(readFileSync(`.agents/licenses/${source.notice}`)) === manifest.noticeSha256,
		"skill package license notice digest");
	check(manifest.version === 1 && manifest.files && !Array.isArray(manifest.files) &&
		manifest.files["SKILL.md"] === source.sha256 && Object.hasOwn(manifest.files, "BROCCOLI.md") &&
		parse(body.split("---")[1]).name === source.parent, "upstream entry or integration missing from package");
	for (const [name, expected] of Object.entries(manifest.files)) {
		check(name.length < 512 && name !== "manifest.json" &&
			name.split("/").every(part => part !== "." && part !== ".." && /^[A-Za-z0-9_.-]+$/.test(part)) &&
			typeof expected === "string" && /^[a-f0-9]{64}$/.test(expected), "invalid packaged file name or digest");
		check(digest(fileBytes(name)) === expected, "modified packaged file " + name);
	}
}

export function checkSkills({ originals = false } = {}) {
	const stages = stageNames();
	for (const name of ["broccoli-tailwind-design-system", "broccoli-better-accessibility"]) {
		if (!includesSkill(registry, name)) continue;
		const design = skills[name];
		ensure(
			design?.scopes.includes("ui") && [...stages].every(stage => stage === "deliver" || design.stages.includes(stage)),
			name + " is required at every working stage of UI",
		);
	}
	for (const [id, required] of Object.entries({
		"frontend-design": ["design", "implement", "verify"],
		"web-design-guidelines": ["design", "implement", "verify"],
		"ui-ux-pro-max": ["requirements", "design", "implement"],
		"bencium-ux-designer": ["requirements", "design", "implement", "verify"],
		accesslint: ["design", "implement", "verify"],
		visualize: ["design", "implement", "verify"],
		"react-native-skills": ["design", "implement", "verify"],
	})) {
		if (!includesSkill(registry, "broccoli-" + id)) continue;
		const skill = skills["broccoli-" + id];
		const scope = id === "react-native-skills" ? "native" : "ui";
		ensure(skill?.scopes.includes(scope) && required.every(stage => skill.stages.includes(stage)),
			"Missing required stage routing for " + id);
	}
	const sha = /^[a-f0-9]{40}$/;
	if (registry.selection === undefined) {
		for (const dir of readdirSync(".agents/skills", { withFileTypes: true })) {
			if (!dir.isDirectory() || !dir.name.startsWith("broccoli-") || Object.hasOwn(skills, dir.name)) continue;
			const meta = parse(read(local(dir.name)).split("---")[1] ?? "");
			ensure(!meta?.metadata?.parent && !existsSync(`.agents/skills/${dir.name}/manifest.json`),
				`${dir.name}: missing parent in skill-sources.yaml`);
		}
	} else {
		for (const id of registry.selection) {
			if (Object.hasOwn(skills, id)) continue;
			const meta = parse(read(local(id)).split("---")[1]);
			ensure(meta?.name === id && !meta.metadata?.parent,
				`${id}: invalid selected skill or missing parent in skill-sources.yaml`);
		}
	}
	for (const [id, s] of Object.entries(skills)) {
		const check = (ok, reason) => ensure(ok, `${id}: ${reason}`);
		check(
			/^broccoli-[a-z0-9-]+$/.test(id) && /^[a-z0-9-]+$/.test(s.parent),
			"skill name",
		);
		check(
			/^[\w.-]+\/[\w.-]+$/.test(s.repo) &&
				(s.path === "." || /^(?:\.(?:agents|claude)\/)?[\w-]+(?:\/[\w-]+)*$/.test(s.path)),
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
			s.scopes.length && s.scopes.every((tag) => coreScopes.includes(tag)),
			"unknown scope",
		);
		const body = read(local(id));
		check(/^[\w-]+\.md$/.test(s.notice) && read(`.agents/licenses/${s.notice}`).trim(), "license");
		if (Object.hasOwn(s, "package")) {
			verifySkillPackage(id, s, body, check);
		} else {
			const meta = parse(body.split("---")[1]);
			check(meta.name === id && meta.metadata?.parent === s.parent, "parent in metadata");
			const file = s.path === "." ? "SKILL.md" : `${s.path}/SKILL.md`;
			check(body.includes(`https://github.com/${s.repo}/blob/${s.commit}/${file})`), "parent link");
			check(meta.license === s.license && body.includes(`(../../licenses/${s.notice})`), "license");
		}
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
