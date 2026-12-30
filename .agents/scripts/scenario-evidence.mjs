import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { ensure } from "./tasks.mjs";

// Filter examples once for both scenario matching and artifact links.
export function markdownProse(body) {
	let fence, comment = false;
	return body.split(/\r?\n/).map(line => {
		if (fence) {
			const end = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(line)?.[1];
			if (end?.startsWith(fence)) fence = undefined;
			return "";
		}
		if (!comment) {
			fence = /^ {0,3}(`{3,}|~{3,})/.exec(line)?.[1];
			if (fence || /^(?: {4}| *\t)/.test(line)) return "";
		}
		if (comment) {
			const end = line.indexOf("-->");
			if (end < 0) return "";
			line = line.slice(end + 3);
		}
		line = line.replace(/<!--.*?-->/g, "");
		comment = line.includes("<!--");
		return comment ? line.slice(0, line.indexOf("<!--")) : line;
	}).join("\n");
}

export function scenarioTitles(body, id, details) {
	let current;
	const names = new Set();
	for (const line of markdownProse(body).split("\n")) {
		const heading = /^ {0,3}#{3,4}[ \t]+Scenario:(.*)$/i.exec(line);
		if (!heading) {
			if (/^ {0,3}#{1,6}[ \t]/.test(line)) current = undefined;
			const field = current && /^ {0,3}- (Fixture|Evidence):[ \t]+(.+)$/.exec(line);
			if (field?.[2].trim()) current[field[1].toLowerCase()] = field[2].trim();
			continue;
		}
		const name = heading[1].replace(/[ \t]+#+[ \t]*$/, "").trim();
		ensure(name, "Missing scenario title in " + id);
		ensure(!names.has(name), "Use distinct scenario titles in " + id + " — " + name);
		names.add(name);
		if (details) {
			current = {};
			details.set(name, current);
		}
	}
	return [...names].sort();
}

export function readScenarios(cwd, id, details) {
	ensure(typeof id === "string" && /^[a-z][a-z0-9-]{0,62}$/.test(id), "Invalid change ID");
	let path = cwd;
	for (const part of ["changes", id, "proposal.md"]) {
		path = join(path, part);
		const stat = lstatSync(path, { throwIfNoEntry: false });
		if (!stat) return [];
		ensure(part === "proposal.md" ? stat.isFile() && stat.nlink === 1 && stat.size <= 262144 : stat.isDirectory(),
			"Expected a local proposal at " + path);
	}
	return scenarioTitles(readFileSync(path, "utf8"), id, details);
}

export function manualExceptions(values, names) {
	const manual = [];
	for (const value of values) {
		const name = names.length ? names.findLast(title => value.startsWith(title + "=")) : null;
		const observation = (name ? value.slice(name.length + 1) : value).trim();
		ensure((!names.length || name) && observation && !manual.some(row => row.name === name),
			"Use one --manual 'Scenario=observation' per exact title, or --manual 'observation' without scenarios");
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
			if (suite !== "Rust tests" && (test.startsWith("[") || !["Workspace tests", "Harness tests"].includes(suite)))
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
