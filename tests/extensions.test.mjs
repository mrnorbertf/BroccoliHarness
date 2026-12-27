import assert from "node:assert/strict";
import { linkSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { resolveExtensions, localPreferences } from "../.agents/scripts/extensions.mjs";

function fixture(t) {
	const root = mkdtempSync(join(tmpdir(), "broccoli-extensions-"));
	t.after(() => rmSync(root, { recursive: true, force: true }));
	const put = (path, body) => {
		const file = join(root, path);
		mkdirSync(dirname(file), { recursive: true });
		writeFileSync(file, body);
		return file;
	};
	const write = (path, body) => put(".broccoli/" + path, body);
	return { root, put, write, read: () => resolveExtensions(root) };
}

const config = "version: 1\nscopes: [media]\nknowledge: [knowledge/project.md]\nprofile: profile.yaml";
const role = [
	'name = "editor"', 'description = "Inspect timeline"', 'sandbox_mode = "read-only"',
	'developer_instructions = "Return observations and evidence"',
].join("\n");
const skill = [
	"---", "name: timeline", "description: Check timeline", "scopes: [media]", "stages: [mediareview, verify]",
	"---", "Check frame boundaries.",
].join("\n");
const workflow = [
	"id: media-feature", "extends: feature", "scopes: [media]", "stages:",
	"  - {insert: mediareview, after: design}", "  - {insert: playback, after: design}",
].join("\n");

test("extensions preserve base milestones, order and provenance across repeated resolution", t => {
	const { put, write, read } = fixture(t);
	assert.deepEqual(read().workflows, {});
	put(".agents/strategies.json", '{"version":1,"weights":{"low":{"solo":1},"high":{"team":1}}}');
	write("config.yaml", config);
	write("profile.yaml", "product: studio");
	write("knowledge/project.md", "Use deterministic providers.");
	write("roles/editor.toml", role);
	write("stages/mediareview/CONTEXT.md", "[editor](../../roles/editor.toml) owns review.");
	write("stages/playback/CONTEXT.md", "[qa](../../../.codex/agents/qa.toml) owns playback.");
	write("skills/timeline/SKILL.md", skill);
	write("workflows/media-feature.yaml", workflow);
	write("strategies.yaml", "version: 2\nweights: {media-feature.medium: {double: 3}, high: {solo: 1}}");
	const value = read();
	assert.deepEqual(value, read());
	assert.deepEqual(value.workflows["media-feature"], {
		extends: "feature", scopes: ["media"],
		stages: ["discovery", "requirements", "design", "mediareview", "playback", "implement", "verify", "deliver"],
	});
	assert.deepEqual(value.skills.timeline, {
		path: ".broccoli/skills/timeline/SKILL.md", scopes: ["media"], stages: ["mediareview", "verify"],
	});
	assert.equal(value.stages.mediareview.owner, "editor");
	assert.equal(value.roles.editor.path, ".broccoli/roles/editor.toml");
	assert.equal(value.stages.playback.owner, "qa");
	assert.deepEqual(value.knowledge, [".broccoli/knowledge/project.md"]);
	assert.equal(value.profile, ".broccoli/profile.yaml");
	assert.deepEqual(value.strategies, {
		version: 2, weights: { low: { solo: 1 }, high: { solo: 1 }, "media-feature.medium": { double: 3 } },
	});
	write("knowledge/project.md", "Revised constraints.");
	assert.notEqual(value.digest, read().digest);
	const before = read().digest;
	write("checks.json", "{}");
	assert.notEqual(before, read().digest);
});

test("variants cannot remove base stages, weaken verify, shadow core or escape a role boundary", t => {
	const { put, write, read } = fixture(t);
	write("stages/preview/CONTEXT.md", "[qa](../../../.codex/agents/qa.toml)");
	const route = stages => write("workflows/preview.yaml", "id: preview\nextends: feature\nstages: " + stages);
	for (const steps of ["[{insert: preview, after: verify}]", "[{insert: preview, after: deliver}]",
		"[{insert: preview, after: missing}]", "[{insert: missing, after: design}]",
		"[{insert: preview, after: discovery}, {insert: preview, after: design}]",
		"[{insert: [preview], after: design}]", "[{delete: verify}]"]) {
		route(steps);
		assert.throws(read, /insertion|anchor|Unknown field/);
	}
	route("[]");
	assert.deepEqual(read().workflows.preview.stages.slice(-2), ["verify", "deliver"]);
	put(".agents/workflows/feature.yaml", "stages: [discovery, requirements, design, implement, deliver]");
	assert.throws(read, /base milestones/);
});

test("reject malformed or conflicting extension definitions", t => {
	for (const [file, body, reason] of [
		["config.yaml", "version: 2", /version/],
		["config.yaml", "version: 1\nscopes: [ui]", /scopes/],
		["config.yaml", "version: 1\nknowledge: [../secret.md]", /knowledge/],
		["config.yaml", "version: 1\nprofile: ../profile.yaml", /profile/],
		["config.yaml", "version: 1\nexecute: shell", /Unknown field/],
		["workflows/feature.yaml", "id: feature\nextends: feature", /reserved workflow/],
		["workflows/fake.yaml", "id: fake\nextends: missing", /base/],
		["stages/verify/CONTEXT.md", "anything", /reserved stage/],
		["stages/fake/CONTEXT.md", "[lead](../../bad/lead.toml)", /stage owner/],
		["roles/lead.toml", role, /reserved role/],
		["roles/editor.toml", role.replace("read-only", "workspace-write"), /read-only/],
		["roles/editor.toml", role + '\napproval_policy = "never"', /Unknown field/],
		["skills/broccoli-change/SKILL.md", skill, /reserved skill/],
		["skills/timeline/SKILL.md", skill, /scopes/],
		["skills/timeline/SKILL.md", skill.replace("media]", "web]"), /stages/],
		["strategies.yaml", "version: 1\nweights: {high: {plain: 1}}", /Unknown field/],
		["strategies.yaml", "version: 1\nweights: {low: {solo: -1}}", /weights/],
		["strategies.yaml", "version: 1\nweights: {research.medium: {double: 1}}", /weights/],
	]) {
		const { write, read } = fixture(t);
		write(file, body);
		assert.throws(read, reason, file);
	}
});

test("extension inputs reject symbolic directories, hard links and oversized data", t => {
	const { root, put, write, read } = fixture(t);
	const local = write("config.yaml", "version: 1");
	const external = put("untrusted", "version: 1");
	symlinkSync(root, join(root, ".broccoli/workflows"), "dir");
	assert.throws(read, /Unsafe/);
	rmSync(join(root, ".broccoli/workflows"));
	rmSync(local);
	linkSync(external, local);
	assert.throws(read, /Unsafe/);
	rmSync(local);
	write("config.yaml", "a".repeat(262145));
	assert.throws(read, /oversized/);
});

test("local preferences bound the session budget without changing the shared digest", t => {
	const { root, put, read } = fixture(t);
	const initial = read().digest;
	assert.deepEqual(localPreferences(root), {});
	const path = ".broccoli.local/config.yaml";
	put(path, "version: 1\nbudget: 5");
	assert.equal(localPreferences(root).budget, 5);
	assert.equal(initial, read().digest);
	for (const budget of ["0", "65", "1.5", "true", "null", '"5"']) {
		put(path, "version: 1\nbudget: " + budget);
		assert.throws(() => localPreferences(root), /budget/);
	}
	put(path, "version: 1\nroles: [lead]");
	assert.throws(() => localPreferences(root), /Unknown field/);
});

test("project extensions cannot shadow previously installed roles, stages or skills", t => {
	for (const [installed, extension] of [
		[".codex/agents/editor.toml", "roles/editor.toml"],
		[".agents/stages/playback/CONTEXT.md", "stages/playback/CONTEXT.md"],
		[".agents/skills/timeline/SKILL.md", "skills/timeline/SKILL.md"],
		[".agents/workflows/media-feature.yaml", "workflows/media-feature.yaml"],
	]) {
		const { put, write, read } = fixture(t);
		put(installed, "Existing project file");
		write(extension, "Conflicting file");
		assert.throws(read, /reserved/);
	}
});
