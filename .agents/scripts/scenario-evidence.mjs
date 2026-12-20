import { existsSync, lstatSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { ensure } from "./tasks.mjs";

function entries(path) {
	return existsSync(path) ? readdirSync(path, { withFileTypes: true }) : [];
}

// Read only the current task's delta. Archiving it must not drop its criteria.
export function readScenarios(cwd, id) {
	const changes = join(realpathSync(cwd), "openspec/changes");
	const archive = join(changes, "archive");
	const roots = entries(archive)
		.filter(entry => /^\d{4}-\d{2}-\d{2}-/.test(entry.name) && entry.name.slice(11) === id)
		.map(entry => join(archive, entry.name));
	if (existsSync(join(changes, id))) roots.push(join(changes, id));
	ensure(roots.length < 2, "Ambiguous OpenSpec changes for " + id);
	if (!roots.length) return [];
	const specs = join(roots[0], "specs");
	const names = [];
	for (const entry of entries(specs)) {
		const file = join(specs, entry.name, "spec.md");
		if (!existsSync(file)) continue;
		ensure(realpathSync(file) === file && lstatSync(file).isFile(), "Expected local scenario file " + file);
		let fence;
		for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
			const marker = /^\s*(`{3,}|~{3,})/.exec(line)?.[1];
			if (marker && !fence) fence = marker;
			else if (marker?.startsWith(fence)) fence = undefined;
			if (marker || fence) continue;
			const name = /^\s*####\s+Scenario:\s*(.+?)\s*$/i.exec(line)?.[1]?.trim();
			if (!name) continue;
			ensure(!names.includes(name), "Use distinct scenario titles in " + id + " — " + name);
			names.push(name);
		}
	}
	return names.sort();
}

export function manualExceptions(values, names) {
	const manual = [];
	for (const value of values) {
		const name = names.length ? names.findLast(title => value.startsWith(title + "=")) : null;
		const observation = (name ? value.slice(name.length + 1) : value).trim();
		ensure((!names.length || name) && observation && !manual.some(row => row.name === name),
			"Use one --manual 'Scenario=observation' per exact title, or --manual 'observation' without a delta");
		manual.push({ name, observation });
	}
	return manual;
}

function rustName(name) {
	return name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "_").replace(/^_|_$/g, "");
}

export function matchScenarios(id, names, steps, manual) {
	const tests = steps.flatMap(step => ["passed", "reused"].includes(step.status)
		? (step.passedTests ?? []).map(test => ({ test, suite: step.name, status: step.status })) : []);
	const prefix = "[" + id + "] ";
	const rust = id.replaceAll("-", "_");
	return (names.length ? names : [null]).map(name => {
		const match = tests.find(({ test, suite }) => {
			if (suite !== "Rust tests")
				return test.startsWith(prefix) && (name ? test === prefix + name : test.slice(prefix.length).trim());
			const [module, leaf] = test.split("::").slice(-2);
			if (module !== rust || !leaf) return false;
			if (!name) return true;
			const slug = rustName(name);
			return slug && leaf === slug && names.filter(other => rustName(other) === slug).length === 1;
		});
		const exception = manual.find(row => row.name === name);
		if (match) return { ...exception, name, ...match };
		return exception ? { ...exception, status: "manual" } : { name, status: "missing" };
	});
}
