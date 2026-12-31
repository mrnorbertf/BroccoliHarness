import { posix } from "node:path";
import { parse, stringify } from "yaml";

const registry = ".agents/skill-sources.yaml";
const skill = /^\.agents\/skills\/([^/]+)\//;

export function catalog(paths) {
	return [...paths].filter(path => skill.test(path) && path.endsWith("/SKILL.md"))
		.map(path => path.match(skill)[1]).sort();
}

// Resolve only shipped IDs. Paths supplied by a caller never enter the file map.
export function resolveSkills(available, choice = "recommended") {
	const ids = choice === "recommended" ? available : choice === "none" ? [] :
		choice.split(",").map(id => "broccoli-" + id.trim().replace(/^broccoli-/, ""));
	for (const id of ids) if (!available.includes(id)) throw Error("Unknown skill " + id + ". Run broccoli skills");
	return [...new Set(ids)].sort();
}

export function selectSkills(files, choice = "recommended", engine = true) {
	if (choice === "recommended" && engine) return;
	const selection = resolveSkills(catalog(files.keys()), choice);
	const data = parse(files.get(registry).toString());
	const skills = Object.fromEntries(Object.entries(data.skills).filter(([id]) => selection.includes(id)));
	const roles = engine ? parse(files.get(".agents/role-sources.yaml").toString()).sources : {};
	const notices = new Set([...Object.values(roles), ...Object.values(skills)].map(item => ".agents/licenses/" + item.notice));
	for (const [path, body] of files) {
		const id = path.match(skill)?.[1];
		if (id) {
			if (!selection.includes(id)) files.delete(path);
		} else if (!engine || (path.startsWith(".agents/licenses/") && !notices.has(path))) {
			if (!notices.has(path)) files.delete(path);
		} else if (path.endsWith(".toml")) {
			files.set(path, body.toString().replace(/\bbroccoli-(?:module|ai|verify|release)\b/g,
				id => selection.includes(id) ? id : "the project guidelines"));
		} else if (path.endsWith(".md") && !path.startsWith(".agents/licenses/")) {
			const text = body.toString().replace(/\[([^\]]+)\]\((?:[./\w-]*\/)?skills\/(broccoli-[\w-]+)\/SKILL.md\)/g,
				(link, label, name) => selection.includes(name) ? link : label === name ? "the project workflow" : label);
			files.set(path, selection.includes("broccoli-ai") ? text :
				text.replace(" via broccoli-ai", "").replace(". Also selects broccoli-ai, once when combined with ai", ""));
		}
	}
	// Preserve external provenance links and only link local files actually installed.
	for (const [path, body] of files) {
		const id = path.match(skill)?.[1];
		if (!id || !path.endsWith(".md") || Object.hasOwn(skills[id] ?? {}, "package")) continue;
		const text = body.toString().replace(/\[([^\]]+)\]\((\.\.?\/[^)#]+)(?:#[^)]*)?\)/g,
			(link, label, target) => files.has(posix.join(posix.dirname(path), target)) ? link : label);
		files.set(path, engine ? text : text.replace(/^(# .+)$/m,
			"$1\n\nUse this project's own tools. Broccoli stage commands and scope flags apply only with the workflow engine."));
	}
	if (engine) files.set(registry, stringify({ version: 1, selection, skills }));
}
