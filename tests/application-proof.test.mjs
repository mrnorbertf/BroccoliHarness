import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { applicationProof, applicationRequired } from "../.agents/scripts/application-proof.mjs";

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "application-proof-"));
	t.after(() => rmSync(cwd, { force: true, recursive: true }));
	const state = { change: "save-task", scope: ["web"] };
	const plan = { project: "product", files: ["apps/web/src/app.tsx"], scenarios: [] };
	const evidenceDir = join(cwd, "evidence");
	for (const dir of [".broccoli", "changes/save-task", "evidence"]) mkdirSync(join(cwd, dir), { recursive: true });
	writeFileSync(join(cwd, "package.json"), JSON.stringify({ scripts: { start: "node server.mjs" } }));
	const observation = {
		version: 1, revision: "head", startup: { status: 200, ready: true },
		smoke: { action: "Reopen the saved title", observed: "One saved title", passed: true },
		logs: { source: "browser and process", errors: 0 },
		recovery: { failed: 0, data: { expected: 2, restored: 2 }, background: { expected: 3, completed: 3 } },
		integrations: [{ name: "local", mode: "real", passed: true, observed: "Read back two persisted rows" }],
	};
	const file = join(evidenceDir, "application-proof.v1.json");
	const args = { cwd, state, plan, sha: "head", evidenceDir, actor: {} };
	const verify = () => applicationProof(args);
	const submit = (updates = {}) => {
		writeFileSync(file, JSON.stringify({ ...observation, ...updates }));
		return verify();
	};
	return { ...args, file, observation, submit, verify };
}

test("Runnable application needs fresh launch, smoke, logs and complete recovery", t => {
	const f = fixture(t);
	assert.ok(applicationRequired(f));
	assert.match(f.verify(), /Missing application/);
	assert.match(f.submit({ revision: "yesterday" }), /candidate/);
	assert.match(f.submit({ startup: { status: 500, ready: true } }), /startup/);
	assert.match(f.submit({ smoke: { passed: true } }), /smoke/);
	assert.match(f.submit({ logs: { source: "backend", errors: 1 } }), /logs/);
	assert.match(f.submit({ recovery: { failed: 3 } }), /failed.*3/);
	assert.match(f.submit({ recovery: { failed: 0, data: { expected: 2, restored: 1 } } }), /data/);
	assert.match(f.submit({ recovery: { failed: 0, data: "not-applicable", background: { expected: 2, completed: 1 } } }), /background/);
	assert.equal(f.submit(), undefined);
	assert.equal(f.actor.application.status, "passed");
	rmSync(f.file);
	symlinkSync(join(f.cwd, "package.json"), f.file);
	assert.match(f.verify(), /Missing application/);
});

test("Real provider and recovery requirements cannot be satisfied by stubs or omissions", t => {
	const f = fixture(t);
	writeFileSync(join(f.cwd, ".broccoli/application.json"), JSON.stringify({ version: 1, real: ["local"], recovery: ["data", "background"] }));
	assert.match(f.submit({ recovery: { failed: 0 } }), /data/);
	assert.match(f.submit({ recovery: { failed: 0, data: { expected: 1, restored: 1 } } }), /background/);
	for (const mode of ["stub", "unverified"]) {
		assert.match(f.submit({ integrations: [{ name: "local", mode, reason: "No credentials" }] }), /local.*No credentials/);
		assert.equal(f.actor.application.status, "blocked");
	}
	assert.equal(f.submit(), undefined);
	writeFileSync(join(f.cwd, "changes/save-task/proposal.md"), "Required real integration: publisher\n");
	assert.match(f.submit(), /publisher/);
	assert.match(f.submit({ integrations: [...f.observation.integrations, { name: "publisher", mode: "real", passed: true }] }), /publisher/);
	assert.equal(f.submit({ integrations: [...f.observation.integrations, { name: "publisher", mode: "real", passed: true, observed: "Draft present in external readback" }] }), undefined);
});

test("Documentation and libraries do not silently become runnable applications", t => {
	const f = fixture(t);
	assert.equal(applicationRequired({ ...f, plan: { project: "product", files: ["docs/notes.md"] }, state: { change: "notes" } }), false);
	writeFileSync(join(f.cwd, "package.json"), "{}");
	assert.equal(applicationRequired(f), false);
	writeFileSync(join(f.cwd, ".broccoli/application.json"), "{}");
	assert.equal(applicationRequired(f), true);
	assert.match(f.submit(), /profile/);
});
