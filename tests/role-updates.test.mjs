import assert from "node:assert/strict";
import test from "node:test";
import { printUpdates, updates } from "../.agents/scripts/upstream.mjs";

const pin = "a".repeat(40);
const head = "b".repeat(40);
const directory = "c".repeat(40);
const blob = "d".repeat(40);
const next = "e".repeat(40);
const source = {
	repo: "team/example",
	path: "agents/role.md",
	roles: ["reviewer", "contract"],
	commit: pin,
	blob,
};

function fixture({ license = pin, entries = [], truncated = false } = {}) {
	const calls = [];
	const request = async (path) => {
		calls.push(path);
		if (path.endsWith("commits/HEAD")) return { sha: head };
		if (path.endsWith(directory)) return { tree: entries, truncated };
		return {
			tree: [
				{ path: "agents", type: "tree", sha: directory },
				{
					path: "LICENSE",
					type: "blob",
					sha: path.endsWith(head) ? license : pin,
				},
			],
		};
	};
	return { calls, request };
}

test("a parent file change names every affected role without flagging neighbours", async () => {
	const sources = {
		shared: source,
		same: { ...source, path: "agents/stable.toml", roles: ["lead"] },
		gone: { ...source, path: "agents/old.md" },
		replaced: { ...source, path: "agents/replaced.md" },
	};
	const original = structuredClone(sources);
	const { request, calls } = fixture({
		entries: [
			{ type: "blob", path: "role.md", sha: next },
			{ type: "blob", path: "stable.toml", sha: blob },
			{ type: "tree", path: "replaced.md", sha: directory },
		],
	});
	const report = await updates(sources, request);
	assert.deepEqual(
		report.map((row) => row.status),
		["changed", "current", "missing", "missing"],
	);
	assert.deepEqual(report[0].roles, ["reviewer", "contract"]);
	assert.equal(report[0].blob, next);
	assert.equal(report[1].blob, blob);
	assert.equal(report[2].blob, null);
	assert.equal(calls.length, 4);
	assert.deepEqual(sources, original);
});

test("a changed root license needs review even for an unchanged role file", async () => {
	const { request } = fixture({
		license: next,
		entries: [{ type: "blob", path: "role.md", sha: blob }],
	});
	const [row] = await updates({ shared: source }, request);
	assert.equal(row.blob, blob);
	assert.equal(row.licenseChanged, true);
	assert.equal(row.status, "changed");
});

test("unavailable or incomplete upstream data is an error, never a deletion", async () => {
	for (const request of [
		async () => {
			throw new Error("offline");
		},
		fixture({ truncated: true }).request,
		fixture({ entries: [{ type: "blob", path: "role.md", sha: "?" }] }).request,
	]) {
		const [row] = await updates({ shared: source }, request);
		assert.equal(row.status, "error");
		assert.deepEqual(row.roles, source.roles);
		assert.ok(row.message);
	}
});

test("text and JSON reports distinguish updates from incomplete checks", async () => {
	const { request } = fixture({
		entries: [{ type: "blob", path: "role.md", sha: next }],
	});
	const report = await updates({ shared: source }, request);
	const lines = [];
	const log = (...parts) => lines.push(parts.join(" "));
	assert.equal(printUpdates(report, false, log), 2);
	assert.match(lines[0], /reviewer, contract.*shared/);
	assert.ok(
		lines[1].includes(
			`https://github.com/team/example/compare/${pin}...${head}`,
		),
	);
	assert.ok(lines[2].includes(next));
	lines.length = 0;
	assert.equal(printUpdates(report, true, log), 2);
	assert.deepEqual(JSON.parse(lines[0]), report);
	const code = (status) => printUpdates([{ status }], true, log);
	assert.equal(code("current"), 0);
	assert.equal(code("missing"), 2);
	assert.equal(printUpdates([...report, { status: "error" }], true, log), 1);
});
