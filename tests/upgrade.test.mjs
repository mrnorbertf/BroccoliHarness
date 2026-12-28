import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	existsSync, linkSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

const cli = resolve("scripts/broccoli.mjs");
const hash = source => createHash("sha256").update(source).digest("hex");
function run(cwd, args, expected = 0) {
	const { status, stderr, stdout } = spawnSync(process.execPath, [cli, ...args], { cwd, encoding: "utf8" });
	assert.equal(status, expected, stderr + stdout);
	return stderr + stdout;
}

function pilot(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-upgrade-"));
	t.after(() => rmSync(cwd, { force: true, recursive: true }));
	run(cwd, ["create", "pilot"]);
	const path = file => join(cwd, "pilot", file);
	const read = file => readFileSync(path(file), "utf8");
	const put = (file, data) => {
		mkdirSync(resolve(path(file), ".."), { recursive: true });
		writeFileSync(path(file), data);
	};
	const manifest = ".agents/managed.json";
	const before = JSON.parse(read(manifest));
	const save = () => put(manifest, JSON.stringify(before));
	// Emulate an earlier managed release and a retired file without running
	// any target code. Package contents and project instructions are local.
	const old = ".agents/workflows/feature.yaml";
	const stale = ".agents/scripts/retired.mjs";
	const fresh = read(old);
	for (const file of [old, stale]) {
		put(file, "previous release\n");
		before.files[file] = hash(read(file));
	}
	save();
	return { path, read, put, save, before, fresh, old, stale, manifest,
		upgrade: (args=[], status=0) => run(cwd, ["upgrade", "pilot", ...args], status) };
}

test("Upgrade preserves extension files, previews changes and converges", t => {
	const { read, put, path, fresh, old, stale, upgrade, manifest } = pilot(t);
	const local = [".broccoli/config.yaml", ".broccoli/skills/editor/SKILL.md",
		".broccoli.local/config.yaml", "AGENTS.md", "README.md", "package.json", ".agents/custom.md"];
	for (const file of local) put(file, "project content");
	const original = read(manifest);
	assert.match(upgrade(["--dry-run"]), /Preview.*changes/);
	assert.equal(read(manifest), original);
	assert.equal(read(old), "previous release\n");
	assert.match(upgrade(), /remove .agents\/scripts\/retired.mjs/);
	assert.equal(read(old), fresh);
	assert.ok(!existsSync(path(stale)));
	for (const file of local) assert.equal(read(file), "project content");
	const files = JSON.parse(read(manifest)).files;
	assert.equal(files[old], hash(fresh));
	assert.equal(files[stale], undefined);
	assert.equal(files[".broccoli/config.yaml"], undefined);
	assert.match(upgrade(), /0 changes/);
});

test("[extension-layer] Reject changed core", t => {
	const { put, read, old, stale, upgrade, manifest } = pilot(t);
	const local = ".agents/scripts/workflow.mjs";
	put(local, "local edit");
	const original = read(manifest);
	assert.match(upgrade([], 1), /Managed file conflicts[\s\S]*workflow.mjs/);
	assert.equal(read(local), "local edit");
	assert.equal(read(manifest), original);
	assert.equal(read(old), "previous release\n");
	assert.equal(read(stale), "previous release\n");
});

test("Upgrade refuses unsafe inventory entries, links and busy workspaces", t => {
	const { path, put, before, save, old, upgrade } = pilot(t);
	for (const file of ["README.md", ".broccoli/config.yaml", ".agents/../AGENTS.md", ".agents/managed.json"]) {
		before.files[file] = hash("local");
		save();
		assert.match(upgrade([], 1), /Invalid managed entry/);
		delete before.files[file];
	}
	save();
	put(".work/edit.yaml", "status: active");
	assert.match(upgrade([], 1), /Unfinished workflow/);
	put(".work/edit.yaml", "status: done");
	linkSync(path(old), path("copy"));
	assert.match(upgrade([], 1), /Unsafe file/);
	rmSync(path("copy"));
	renameSync(path(".agents/workflows"), path("moved"));
	symlinkSync(path("moved"), path(".agents/workflows"), "dir");
	assert.match(upgrade([], 1), /Unsafe directory/);
});

test("Upgrade requires a manifest unless legacy bytes match the pinned release", t => {
	const { path, put, upgrade, manifest } = pilot(t);
	rmSync(path(manifest));
	put(".agents/VERSION", "0.1.0\n");
	assert.match(upgrade([], 1), /Missing .agents\/managed.json/);
	put(".agents/VERSION", "0.6.0\n");
	assert.match(upgrade([], 1), /Managed file conflicts/);
	assert.ok(!existsSync(path(manifest)));
});

test("Upgrade restores the previous bytes if saving the new inventory fails", t => {
	const { path, read, old, stale, manifest, before, put, save } = pilot(t);
	before.version = "0.6.1";
	put(".agents/VERSION", "0.6.1\n");
	before.files[".agents/VERSION"] = hash(read(".agents/VERSION"));
	save();
	const original = read(manifest);
	const fault = path("inject-failure.cjs");
	writeFileSync(fault, `
		const fs = require("node:fs");
		const save = fs.writeFileSync;
		fs.writeFileSync = (file, ...args) => {
			if (require("node:path").basename(file) === "managed.json") throw Error("Injected failure");
			return save(file, ...args);
		};
		require("node:module").syncBuiltinESMExports();
	`);
	const result = spawnSync(process.execPath, ["--require", fault, cli, "upgrade", path(".")], {encoding: "utf8"});
	assert.equal(result.status, 1);
	assert.match(result.stderr, /Injected failure/);
	assert.equal(read(old), "previous release\n");
	assert.equal(read(stale), "previous release\n");
	assert.equal(read(manifest), original);
	assert.equal(read(".agents/VERSION"), "0.6.1\n");
	assert.ok(!existsSync(path(".broccoli-upgrade")));
});

test("Upgrade preserves concurrent writes and retains backups", t => {
	const { path, read, old, stale, manifest } = pilot(t);

	const fault = path("inject-failure.cjs");
	writeFileSync(fault, `
		const fs = require("node:fs");
		const save = fs.writeFileSync;
		fs.writeFileSync = (file, ...args) => {
			if (require("node:path").basename(file) === "managed.json") save(file, "concurrent");
			return save(file, ...args);
		};
		require("node:module").syncBuiltinESMExports();
	`);
	const result = spawnSync(process.execPath, ["--require", fault, cli, "upgrade", path(".")], {encoding: "utf8"});
	assert.equal(result.status, 1);
	assert.match(result.stderr, /Concurrent change/);
	assert.equal(read(old), "previous release\n");
	assert.equal(read(stale), "previous release\n");
	assert.equal(read(manifest), "concurrent");
	assert.ok(existsSync(path(".broccoli-upgrade")));
});

test("Promoting a project lesson preserves the core inventory", t => {
	const {path, put, upgrade, read} = pilot(t);
	upgrade();
	put("docs/results.md","Verified coverage");
	const result = spawnSync(process.execPath,[resolve(".agents/scripts/feedback.mjs"),"promote","api","skill","Validate timing before delivery.","--reviewed","docs/results.md#L1"],{cwd:path(".")});
	assert.equal(result.status,0,String(result.stderr));
	assert.match(read(".broccoli/knowledge/project.md"), /Validate timing/);
	assert.match(upgrade(["--dry-run"]), /0 changes/);
});

test("0.9.0 checkpoint migration requires opt-in to resume and never replaces task state", t => {
	const { read, put, path, before, save, upgrade } = pilot(t);
	before.version = "0.9.0";
	put(".agents/VERSION", "0.9.0\n");
	before.files[".agents/VERSION"] = hash(read(".agents/VERSION"));
	save();
	const task = ".work/continued.yaml";
	const checkpoint = "version: 1\nchange: continued\nstatus: blocked\nhistory: []\ngraph: &shared {nodes: 4}\nartifacts: {graph: *shared}\n";
	const snapshot = ".work/legacy-acceptance.json";
	put(task, checkpoint);
	assert.match(upgrade([], 1), /Unfinished workflow/);
	put(".work/continued.writer", "busy");
	assert.match(upgrade(["--resume-workflows"], 1), /Busy workflow/);
	rmSync(path(".work/continued.writer"));
	assert.match(upgrade(["--dry-run", "--resume-workflows"]), /Preview[\s\S]*legacy-acceptance.json/);
	assert.ok(!existsSync(path(snapshot)));
	assert.match(upgrade(["--resume-workflows"]), /Upgrade 0.9.0 → 0.9.1/);
	assert.equal(read(task), checkpoint);
	assert.deepEqual(JSON.parse(read(snapshot)).entries.map(({id, status}) => ({id, status})),
		[{id: "continued", status: "blocked"}]);
	assert.match(upgrade(["--dry-run"]), /0 changes/);
});
