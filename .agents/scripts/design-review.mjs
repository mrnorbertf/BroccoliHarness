// Keep the goal card separate from private reviewer observations and the scorer.
import { readFileSync } from "node:fs";
function requireValue(test, message) {
	if (!test) throw Error(message);
}
const note = text => typeof text === "string" && text.trim().length >= 3;
const series = list => Array.isArray(list) && list.every(note);

export function composition(plan) {
	requireValue(series(plan.alternatives) && new Set(plan.alternatives).size >= 2, "Compare layouts");
	requireValue(Array.isArray(plan.items) && plan.items.length, "List facts and actions");
	const seen = new Set();
	for (const { fact, owner, change, narrow, wide } of plan.items) {
		requireValue([fact, owner, narrow, wide].every(note) && ["stay","move","merge","remove"].includes(change), "Map both pane widths");
		const key = fact.trim().toLowerCase();
		requireValue(!seen.has(key), "Duplicate owner for "+fact);
		seen.add(key);
	}
	requireValue(plan.items.filter(i => i.primary && i.change !== "remove").length === 1, "Choose one primary action");
	return { owners: seen.size };
}

export function score(key, observations) {
	requireValue(Array.isArray(key) && key.length && Array.isArray(observations), "Supply cases and observations");
	const expected = new Map(key.map(item => [item.id, item.defects]));
	requireValue(expected.size === key.length, "Duplicate case");
	let misses = 0, falseRejections = 0, confirmed = 0;
	for (const { id, defects, annotation } of observations) {
		const known = expected.get(id);
		requireValue(note(id) && note(annotation) && series(known) && series(defects), "Missing or repeated review");
		expected.delete(id);
		if (!known.length && defects.length) falseRejections++;
		for (const issue of known) {
			if (defects.includes(issue)) confirmed++;
			else misses++;
		}
	}
	requireValue(!expected.size, "Unreviewed cases");
	return { confirmed, misses, falseRejections, pass: misses === 0 && falseRejections === 0 };
}

export function journey(record) {
	const { goal, outcome, evaluator, steps, wrongTurns, hints, completed, recovery, fixture, revision } = record;
	requireValue([goal, outcome, evaluator, recovery, fixture, revision].every(note) && series(steps) && steps.length &&
		series(wrongTurns) && series(hints) && typeof completed === "boolean", "Incomplete journey evidence");
	requireValue(!wrongTurns.length || note(record.regression), "Link friction to a regression case");
	return { completed, wrongTurns: wrongTurns.length, assistance: hints.length, pass: completed && !hints.length };
}

if (import.meta.main) {
	const [action, ...files] = process.argv.slice(2);
	const fn = new Map(Object.entries({ composition, score, journey })).get(action);
	requireValue(fn && files.length === fn.length, "Use composition PLAN, score KEY OBSERVATIONS or journey RECORD");
	const summary = fn(...files.map(file => JSON.parse(readFileSync(file, "utf8"))));
	console.log(JSON.stringify(summary));
	if (summary.pass === false) process.exitCode = 1;
}
