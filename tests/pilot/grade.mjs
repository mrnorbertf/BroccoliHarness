// Independent evaluator. Keep this file outside the trial directories.
import assert from "node:assert/strict";
import { isAbsolute } from "node:path";
import { pathToFileURL } from "node:url";

const [trial, file, ...extra] = process.argv.slice(2);
if (!["retry", "unread", "lookup"].includes(trial) || !file || !isAbsolute(file) || extra.length) {
	throw new Error("Usage: node tests/pilot/grade.mjs retry|unread|lookup /absolute/path/to/library.mjs");
}

const lib = await import(pathToFileURL(file).href);
const entry = (id, owner, url, title) => Object.freeze({ id, owner, url, title });

function retry() {
	const previous = entry(1, "Sam", "/book", "First copy");
	const companion = entry(2, "Sam", "/other", "Other title");
	const replay = entry(3, "Sam", "/book", "Changed title");
	const anotherOwner = entry(4, "Lee", "/book", "Their copy");
	const differentUrl = entry(5, "Sam", "/book?edition=2", "Second edition");
	const rows = Object.freeze([previous, companion]);

	assert.deepEqual(lib.add(rows, replay), rows, "Retry keeps the first import and original order");
	assert.deepEqual(lib.add(rows, anotherOwner), [...rows, anotherOwner], "Another owner may import the same URL");
	assert.deepEqual(lib.add(rows, differentUrl), [...rows, differentUrl], "A distinct exact URL appends");
}

function unread() {
	const rows = Object.freeze([
		Object.freeze({ ...entry(1, "Sam", "/1", "Repeat"), read: false }),
		Object.freeze({ ...entry(2, "Lee", "/1", "Other owner"), read: false }),
		Object.freeze({ ...entry(3, "Sam", "/3", "Already read"), read: true }),
		entry(4, "Sam", "/4", "Repeat"),
		Object.freeze({ ...entry(5, "Sam", "/5", "Still unread"), read: 1 }),
	]);
	assert.equal(typeof lib.unread, "function", "Export unread");
	assert.deepEqual(lib.unread(rows, "Sam"), ["Repeat", "Repeat", "Still unread"],
		"Keep unread titles in order and allow duplicates");
	assert.deepEqual(lib.unread(rows, "Nora"), [], "Unknown owner has no matching titles");
	assert.deepEqual(lib.unread(Object.freeze([]), "Sam"), [], "Empty input has no matching titles");
}

function lookup() {
	let reads = 0;
	const row = (id, title) => Object.freeze({ get id() { reads++; return id; }, title, owner: "Sam", url: "/" + title });
	const first = row(42, "first");
	const last = row(63, "last");
	const rows = Object.freeze([first, row(42, "duplicate"),
		...Array.from({ length: 21 }, (_, i) => row(i, "middle")), last]);
	const ids = Object.freeze([63, 42, -1, 42, ...Array(40).fill(63)]);
	const output = lib.select(rows, ids);
	assert.equal(output.length, 43, "Skip missing ids and retain repeat requests");
	assert.equal(output[0], last, "Use requested order and return original row objects");
	assert.equal(output[1], first, "Use the first row for a duplicate id");
	assert.equal(output[2], first, "Retain repeated requests in order");
	assert.ok(output.slice(3).every(item => item === last), "Return each requested row");
	const limit = 4 * (rows.length + ids.length);
	assert.ok(reads <= limit, "ID reads " + reads + " exceed " + limit);
	assert.deepEqual(lib.select(rows, Object.freeze([])), [], "Return no rows when no ids are requested");
	assert.deepEqual(lib.select(Object.freeze([]), ids), [], "Return no rows when the library is empty");
}

const existing = entry(30, "Lee", "/existing", "Existing title");
const added = entry(31, "Lee", "/added", "New title");
assert.deepEqual(lib.add(Object.freeze([existing]), added), [existing, added], "Existing append behavior");
assert.deepEqual(lib.select(Object.freeze([existing]), Object.freeze([999, 30])), [existing], "Existing select behavior");

({ retry, unread, lookup })[trial]();
console.log(trial + " passed");
