// The pilot copies only library.mjs and the visible examples into each agent's directory.
export const library = `export function add(rows, item) {
  return [...rows, item];
}

export function select(rows, ids) {
  return ids.map(id => rows.find(row => row.id === id)).filter(Boolean);
}
`;

export const trials = {
	retry: {
		route: "bugfix", title: "Retry an import",
		request: "Fix add(rows, item). A retry with the same owner and exact URL must preserve the first entry and the original order, even when the title or id changed. A different owner can import that URL. Append new entries. No mutation.",
		partial: 'const item = { id: 1, owner: "A", url: "/a" };\n  assert.deepEqual(lib.add([item], item), [item]);',
	},
	unread: {
		route: "feature", title: "List unread titles",
		request: "Export unread(rows, owner). Return only that owner's unread titles in input order, retaining duplicates. Only read === true counts as read. Preserve inputs.",
		partial: 'assert.deepEqual(lib.unread([{ owner: "A", title: "Book" }], "A"), ["Book"]);',
	},
	lookup: {
		route: "improvement", title: "Select titles in linear time",
		request: "Make select(rows, ids) linear in rows plus ids. Keep the first row per id, requested order, repeated requests and the original row objects. Skip missing ids. No mutation. Use at most four times (rows.length + ids.length) row.id reads for any input.",
		partial: 'let reads = 0;\n  const rows = Array.from({ length: 20 }, (_, i) => ({ get id() { reads++; return i; } }));\n  lib.select(rows, Array(20).fill(19));\n  assert.ok(reads <= 160);',
	},
};

export const smoke = `import test from "node:test";
import assert from "node:assert/strict";
import * as lib from "../library.mjs";

test("Existing imports and selections", () => {
  const a = { id: 1, owner: "A", url: "/a" };
  assert.deepEqual(lib.add([], a), [a]);
  assert.deepEqual(lib.select([a], [1, 3]), [a]);
});
`;
