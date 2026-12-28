export const add = (rows, item) => rows.some(r => r.owner === item.owner && r.url === item.url)
	? rows : [...rows, item];
export const unread = (rows, owner) => rows.filter(r => r.owner === owner && r.read !== true).map(r => r.title);
export function select(rows, ids) {
	const first = new Map();
	for (const r of rows) if (!first.has(r.id)) first.set(r.id, r);
	return ids.map(id => first.get(id)).filter(Boolean);
}
export function importBatch(rows, owner, items) {
	const result = [...rows], addedIds = [];
	for (const { id, url, title } of items) {
		if (!url.trim() || !title.trim()) throw new TypeError();
		if (result.some(row => row.owner === owner && row.url === url)) continue;
		result.push({ id, owner, url, title: title.trim() });
		addedIds.push(id);
	}
	return { rows: result, addedIds };
}
export function createReadingStore(initial) {
	const rows = structuredClone(initial);
	const receipts = new Map();
	return {
		list: owner => structuredClone(rows.filter(row => row.owner === owner)),
		async setRead(owner, { id, read, expectedVersion, requestId }) {
			const key = JSON.stringify([owner, requestId]);
			const payload = JSON.stringify([id, read, expectedVersion]);
			const old = receipts.get(key);
			if (old) return old.payload === payload
				? { status: "updated", version: old.version } : { status: "request-conflict" };
			const row = rows.find(row => row.owner === owner && row.id === id);
			if (!row) return { status: "missing" };
			if (row.version !== expectedVersion) return { status: "conflict", version: row.version };
			row.read = read;
			row.version++;
			receipts.set(key, { payload, version: row.version });
			return { status: "updated", version: row.version };
		}
	};
}
