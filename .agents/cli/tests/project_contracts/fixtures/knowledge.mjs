import { createInterface } from "node:readline";
import { plan, knowledgeIndex } from "./.agents/scripts/plan.mjs";
import { fixture, commitFixture, benchmark } from "./scripts/knowledge-benchmark.mjs";

const fixtures = [];
const indexes = [];
const entries = new WeakMap();
let sequence = 0;

function entryId(entry) {
	if (!entry) return null;
	if (!entries.has(entry)) entries.set(entry, ++sequence);
	return entries.get(entry);
}

function run({ op, root, index, input, env, marker }) {
	switch (op) {
		case "fixture": {
			const copy = fixture(root || undefined);
			fixtures.push(copy);
			return copy.root;
		}
		case "commit":
			commitFixture(root);
			return null;
		case "newIndex":
			indexes.push(knowledgeIndex(root));
			return indexes.length - 1;
		case "compare": {
			const cache = indexes[index];
			let expected, actual, expectedError, actualError;
			try { expected = plan(input); } catch (error) {
				expectedError = { message: error.message, code: error.code };
			}
			try { actual = plan(input, cache); } catch (error) {
				actualError = { message: error.message, code: error.code };
			}
			return { expected, actual, expectedError, actualError, entry: entryId(cache.entry),
				retainedMarker: JSON.stringify([cache.entry, actual]).includes(marker) };
		}
		case "plan":
			return plan(input);
		case "benchmark":
			return benchmark(root, input);
		case "environment":
			for (const [key, value] of Object.entries(env))
				if (value == null) delete process.env[key];
				else process.env[key] = value;
			return null;
		default:
			throw new Error("Unknown fixture operation");
	}
}
try {
	for await (const line of createInterface({ input: process.stdin })) {
		try {
			const value = run(JSON.parse(line));
			console.log(JSON.stringify({ value }));
		} catch (error) {
			console.log(JSON.stringify({ error: { message: error.message, code: error.code } }));
		}
	}
} finally {
	for (const { cleanup } of fixtures.reverse()) cleanup();
}
