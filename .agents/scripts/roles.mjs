import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { parse as parseToml } from "smol-toml";
import { parse } from "yaml";
import { ensure, read, roleFor, route, routes } from "./tasks.mjs";

const registry = parse(read(".agents/role-sources.yaml"));
ensure(registry.version === 1, "Unknown version of role-sources.yaml");
const { roles, sources } = registry;
const readOnly = [
	"analyst",
	"architect",
	"reviewer",
	"release",
	"explorer",
	"contract",
];
const efforts = new Set([
	"none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra", "persistent",
]);
const required = ["lead", "implementer", "qa", ...readOnly];
export const roleSources = Object.fromEntries(
	Object.entries(sources).map(([id, source]) => [
		id,
		{
			...source,
			roles: Object.keys(roles).filter((role) =>
				Object.hasOwn(roles[role].parents, id),
			),
		},
	]),
);

const sha256 = (data) => createHash("sha256").update(data).digest("hex");

export function checkRoles({ originals = false } = {}) {
	for (const role of required)
		ensure(
			Object.hasOwn(roles, role),
			role + ": no entry in role-sources.yaml",
		);
	const visited = new Set();
	for (const [id, s] of Object.entries(roleSources)) {
		const check = (ok, msg) => ensure(ok, id + ": " + msg);
		check(/^[a-z0-9-]+$/.test(id) && s.roles.length, "no role mapping");
		check(
			/^[\w-]+\/[\w.-]+$/.test(s.repo) &&
				s.path
					.split("/")
					.every(
						(part) => /^[\w.-]+$/.test(part) && part !== "." && part !== "..",
					) &&
				/\.(md|toml)$/.test(s.path),
			"source path",
		);
		const location = s.repo + "/" + s.path;
		check(!visited.has(location), "duplicate source");
		visited.add(location);
		check(
			[s.blob, s.commit].every((v) => /^[a-f0-9]{40}$/.test(v)) &&
				/^[a-f0-9]{64}$/.test(s.sha256),
			"incomplete version pin",
		);
		check(
			s.license === "MIT" &&
				s.notice === s.repo.split("/")[0] + ".md" &&
				sha256(readFileSync(".agents/licenses/" + s.notice)) === s.noticeSha256,
			"license or notice",
		);
		if (originals) {
			const bytes = readFileSync("vendor/roles/" + id + ".orig");
			const blob = createHash("sha1")
				.update("blob " + bytes.length + "\0")
				.update(bytes)
				.digest("hex");
			check(
				sha256(bytes) === s.sha256 && blob === s.blob,
				"modified snapshot or Git blob",
			);
		}
	}
	if (originals)
		for (const file of readdirSync("vendor/roles")) {
			if (file.endsWith(".orig"))
				ensure(
					Object.hasOwn(sources, file.slice(0, -5)),
					file + ": orphan snapshot",
				);
		}
	for (const [role, { parents }] of Object.entries(roles)) {
		ensure(/^[a-z]+$/.test(role), "Invalid role ID");
		const body = read(".codex/agents/" + role + ".toml");
		const config = parseToml(body);
		ensure(
			config.name === "broccoli_" + role &&
				config.description?.trim() &&
				config.developer_instructions?.trim(),
			role + ": incomplete TOML",
		);
		// Existing products may still inherit both settings from the parent.
		const { model, model_reasoning_effort: effort } = config;
		if (originals || model !== undefined || effort !== undefined) {
			ensure(
				typeof model === "string" && /^\S+$/.test(model) && efforts.has(effort),
				role + ": check model and model_reasoning_effort",
			);
		}
		const sandbox = readOnly.includes(role) ? "read-only" : undefined;
		ensure(config.sandbox_mode === sandbox, role + ": modified sandbox_mode");
		const links = body
			.split(/\r?\n/)
			.filter((line) => line.startsWith("# parent: "));
		ensure(
			links.length > 0 && links.length === Object.keys(parents).length,
			role + ": parent count",
		);
		for (const [id, adaptation] of Object.entries(parents)) {
			const s = roleSources[id];
			ensure(
				s &&
					adaptation.trim() &&
					links.includes(
						`# parent: ${id} https://github.com/${s.repo}/blob/${s.commit}/${s.path}`,
					),
				role + ": parent link " + id,
			);
		}
	}
	for (const stage of new Set(routes.flatMap(route)))
		ensure(
			Object.hasOwn(roles, roleFor(stage)),
			stage + ": unknown owner",
		);
	return {
		roles: Object.keys(roles).length,
		sources: Object.keys(sources).length,
		links: Object.values(roleSources).reduce((n, s) => n + s.roles.length, 0),
	};
}

if (import.meta.main) {
	try {
		const counts = checkRoles({
			originals: process.argv.includes("--originals"),
		});
		console.log("Verified roles, sources and links", counts);
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
