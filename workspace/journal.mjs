import { DatabaseSync } from "node:sqlite";
import { mkdirSync, chmodSync } from "node:fs";
import { join } from "node:path";
import { digest, check } from "./project.mjs";

export function journal(directory) {
	mkdirSync(directory, { mode: 0o700, recursive: true });
	const file = join(directory, "workspace.sqlite");
	const db = new DatabaseSync(file);
	chmodSync(file, 0o600);
	// Exclusive mode retains the lock across commits and releases it on process death.
	db.exec(`PRAGMA locking_mode=EXCLUSIVE;
    BEGIN EXCLUSIVE;
    CREATE TABLE IF NOT EXISTS session (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS requests (id TEXT PRIMARY KEY, signature TEXT NOT NULL, outcome TEXT);
    COMMIT;`);
	const state = JSON.parse(db.prepare("SELECT data FROM session WHERE id=1").get()?.data || "null") || {
		cards: {},
		queue: [],
		limit: 1,
		paused: false,
	};
	const save = () =>
		db.prepare("INSERT OR REPLACE INTO session VALUES(1,?)").run(JSON.stringify(state));
	function intent(body) {
		const id = body.requestId;
		check(typeof id === "string" && /^[a-zA-Z0-9_-]{8,100}$/.test(id), "Expected a request ID");
		const sig = digest(JSON.stringify(body, Object.keys(body).sort()));
		const old = db.prepare("SELECT * FROM requests WHERE id=?").get(id);
		if (old) {
			check(old.signature === sig, "Request ID is already bound to another action.");
			check(old.outcome, "Interrupted action. Refresh and inspect the current task before retrying.");
			return JSON.parse(old.outcome);
		}
		db.prepare("INSERT INTO requests VALUES(?,?,NULL)").run(id, sig);
		return null;
	}
	function finish(id, outcome) {
		db.exec("BEGIN");
		try {
			save();
			db.prepare("UPDATE requests SET outcome=? WHERE id=?").run(JSON.stringify(outcome), id);
			db.exec("COMMIT");
		} catch (error) {
			db.exec("ROLLBACK");
			throw error;
		}
		return outcome;
	}
	return { state, save, intent, finish, close: () => db.close() };
}
