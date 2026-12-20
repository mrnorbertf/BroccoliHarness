// Keep independent checks outside every trial checkout.
import assert from "node:assert/strict";
import { isAbsolute } from "node:path";
import { pathToFileURL } from "node:url";
import { scale } from "./scale.mjs";

const [trial, file, ...extra] = process.argv.slice(2);
if (!Object.hasOwn(scale, trial) || !file || !isAbsolute(file) || extra.length)
	throw new Error("Usage: node tests/pilot/grade-scale.mjs medium|complex /absolute/path/to/library.mjs");

const lib = await import(pathToFileURL(file).href);
const row = (id, owner, url, title, state) => Object.freeze({ id, owner, url, title, ...state });

function gradeBatch() {
	assert.equal(typeof lib.importBatch, "function", "Export importBatch");
	const existing = row(11, "Lee", "/saved", "Already saved");
	const anotherOwner = row(12, "Jo", "/shared", "Someone else's copy");
	const rows = Object.freeze([existing, anotherOwner]);
	const items = Object.freeze([
		Object.freeze({ id: 31, url: "/saved", title: "Skipped" }),
		Object.freeze({ id: 32, url: "/shared", title: "  Shared edition ", owner: "Jo" }),
		Object.freeze({ id: 33, url: "/shared", title: "Within-batch duplicate" }),
		Object.freeze({ id: 34, url: "/shared ", title: "\tExact URL\n" }),
	]);
	const result = lib.importBatch(rows, "Lee", items);
	assert.deepEqual(result, {
		rows: [existing, anotherOwner, row(32, "Lee", "/shared", "Shared edition"), row(34, "Lee", "/shared ", "Exact URL")],
		addedIds: [32, 34],
	});
	assert.equal(result.rows[0], existing, "Preserve existing row identities");
	assert.equal(result.rows[1], anotherOwner, "Preserve other owners' row identities");
	assert.deepEqual(lib.importBatch(rows, "Lee", []), { rows, addedIds: [] });

	assert.throws(() => lib.importBatch(rows, "Lee", [
		{ id: 43, url: "/first", title: "Valid" },
		{ id: 44, url: "/saved", title: " \t " },
	]), TypeError, "Validate the entire batch, including duplicates");
	assert.throws(() => lib.importBatch(rows, "Lee", [
		{ id: 47, url: " \t ", title: "Title" },
	]), TypeError, "Reject blank URLs");
	assert.deepEqual(lib.importBatch(rows, "Lee", [{ id: 43, url: "/first", title: "Valid" }]).addedIds, [43]);
}

async function gradeUpdates() {
	assert.equal(typeof lib.createReadingStore, "function", "Export createReadingStore");
	const first = row(5, "Lee", "/first", "First", { read: false, version: 3 });
	const otherOwner = row(5, "Jo", "/foreign", "Foreign", { read: false, version: 12 });
	const second = row(8, "Lee", "/second", "Second", { read: false, version: 3 });
	const rows = Object.freeze([first, otherOwner, second]);
	const store = lib.createReadingStore(rows);

	assert.deepEqual(store.list("Lee"), [first, second], "List owner rows in input order");
	assert.deepEqual(store.list("None"), []);
	Reflect.set(store.list("Lee")[0], "title", "Tampered");
	assert.deepEqual(store.list("Lee"), [first, second], "Lists must not expose mutable store rows");

	const competing = [
		Object.freeze({ id: 5, read: true, expectedVersion: 3, requestId: "race-a" }),
		Object.freeze({ id: 5, read: false, expectedVersion: 3, requestId: "race-b" }),
	];
	const attempts = competing.map(request => store.setRead("Lee", request));
	for (const attempt of attempts) assert.equal(typeof attempt?.then, "function", "Return a promise");
	const results = await Promise.all(attempts);
	const winning = results.findIndex(result => result.status === "updated");
	assert.ok(winning >= 0, "One writer must update");
	assert.deepEqual(results[winning], { status: "updated", version: 4 });
	assert.deepEqual(results[1 - winning], { status: "conflict", version: 4 }, "Stale concurrent writer must conflict");
	assert.equal(store.list("Lee")[0].read, competing[winning].read);
	assert.deepEqual(store.list("Jo"), [otherOwner], "Concurrent updates must stay within their owner");

	const winner = competing[winning];
	const retryAtCurrentVersion = { ...competing[1 - winning], expectedVersion: 4 };
	assert.deepEqual(await store.setRead("Lee", retryAtCurrentVersion), { status: "updated", version: 5 },
		"A failed conflict must not reserve the request ID");

	Reflect.set(results[winning], "version", 999);
	assert.deepEqual(await store.setRead("Lee", winner), { status: "updated", version: 4 },
		"Replay the unmodified original receipt after later writes");
	assert.deepEqual(store.list("Lee"), [{ ...first, read: retryAtCurrentVersion.read, version: 5 }, second],
		"Old replays must not change current rows or increment versions");

	for (const changes of [{ read: !winner.read }, { expectedVersion: 5 }, { id: 8 }]) {
		assert.deepEqual(await store.setRead("Lee", { ...winner, ...changes }), { status: "request-conflict" });
	}
	assert.deepEqual(store.list("Lee"), [{ ...first, read: retryAtCurrentVersion.read, version: 5 }, second]);
	assert.deepEqual(await store.setRead("Other", winner), { status: "missing" });
	assert.deepEqual(await store.setRead("Jo", winner), { status: "conflict", version: 12 });
	assert.deepEqual(await store.setRead("Jo", { ...winner, expectedVersion: 12 }), { status: "updated", version: 13 },
		"Owners may reuse the same request ID");

	const missingThenValid = { id: 999, read: true, expectedVersion: 3, requestId: "missing" };
	assert.deepEqual(await store.setRead("Lee", missingThenValid), { status: "missing" });
	const valid = { ...missingThenValid, id: 8 };
	assert.deepEqual(await Promise.all([store.setRead("Lee", valid), store.setRead("Lee", valid)]), [
		{ status: "updated", version: 4 },
		{ status: "updated", version: 4 },
	], "Concurrent identical requests must both observe the same receipt");
	assert.deepEqual(store.list("Lee")[1], { ...second, read: true, version: 4 });
	assert.deepEqual(lib.createReadingStore(rows).list("Lee"), [first, second], "Store instances start independently");
}

const existing = row(60, "Lee", "/original", "Original");
const added = row(61, "Lee", "/new", "New");
assert.deepEqual(lib.add(Object.freeze([existing]), added), [existing, added], "Existing append behavior");
assert.deepEqual(lib.select(Object.freeze([existing]), Object.freeze([999, 60])), [existing], "Existing select behavior");

if (trial === "medium") gradeBatch();
else await gradeUpdates();
console.log(trial + " passed");
