// Briefs and visible interruption tests for the larger reading-list trials.
export const scale = {
	medium: {
		route: "feature", title: "Validate and merge a batch import",
		request: [
			"Export importBatch(rows, owner, items), returning { rows, addedIds }.",
			"Each item has a numeric id supplied by the caller and string url and title fields.",
			"If any item has a blank title or blank URL after trimming, throw TypeError and leave all inputs unchanged.",
			"Keep existing rows in order and preserve their object identities.",
			"Skip URLs already present for the requested owner, including duplicates earlier in the batch.",
			"Use exact URLs for comparison and storage, and let other owners import the same URL.",
			"Append new rows as { id, owner, url, title } in batch order with titles trimmed and owner taken from the argument.",
			"Return the new IDs in that same order. The caller supplies distinct IDs for items and existing rows.",
		].join(" "),
		partial: [
			'const item = { id: 1, url: "/new", title: " Book " };',
			'assert.deepEqual(lib.importBatch([], "Sam", [item]), { rows: [{ id: 1, owner: "Sam", url: "/new", title: "Book" }], addedIds: [1] });',
		].join("\n  "),
	},
	complex: {
		route: "feature", title: "Retry a concurrent reading-state update",
		request: [
			"Export createReadingStore(rows), returning { list, setRead } for one in-memory store.",
			"Initial rows have read booleans and integer version fields. An ID is unique within an owner but can occur under multiple owners.",
			"list(owner) returns copies of that owner's current rows in input order.",
			"setRead(owner, { id, read, expectedVersion, requestId }) returns a promise and requestId is a nonempty string.",
			"On the first successful update set read, increment that row's version exactly once, and resolve with { status: 'updated', version }.",
			"If the owner has no such row, resolve with { status: 'missing' }. If expectedVersion is stale, resolve with { status: 'conflict', version } using the current version.",
			"Concurrent distinct requests for the same row and version must produce one update and one conflict. Do not require a specific winner.",
			"Remember successful requests for the lifetime of the store, scoped to the owner and requestId.",
			"An identical retry returns the original success receipt even after newer updates or a lost response. It never mutates the row again.",
			"Reusing a successful requestId with a different id, read, or expectedVersion resolves with { status: 'request-conflict' } and leaves rows unchanged.",
			"Missing and conflict results do not reserve the requestId. Preserve input rows and prevent mutation through returned rows or receipts.",
		].join(" "),
		partial: [
			'const rows = [{ id: 1, owner: "Sam", url: "/book", title: "Book", read: false, version: 0 }];',
			'const store = lib.createReadingStore(rows);',
			'return store.setRead("Sam", { id: 1, read: true, expectedVersion: 0, requestId: "first" }).then(result => {',
			'  assert.deepEqual(result, { status: "updated", version: 1 });',
			'  assert.equal(store.list("Sam")[0].read, true);',
			'});',
		].join("\n  "),
	},
};
