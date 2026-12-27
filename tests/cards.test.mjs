import assert from "node:assert/strict";
import { linkSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { buildCard, snapshot } from "../.agents/scripts/cards.mjs";

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-cards-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	const put = (path, body) => {
		mkdirSync(dirname(join(cwd, path)), { recursive: true });
		writeFileSync(join(cwd, path), body);
	};
	put(".agents/stages/design/CONTEXT.md", "Design the feature");
	put(".agents/stages/verify/CONTEXT.md", "Verify independently");
	put(".codex/agents/architect.toml", 'name="architect"');
	put(".codex/agents/qa.toml", 'name="qa"');
	put(".agents/skill-sources.yaml", `version: 1
skills:
  broccoli-layout: { stages: [design], scopes: [ui] }
  broccoli-test: { stages: [verify], scopes: [ui] }
  broccoli-tailwind-design-system: { stages: [design, verify], scopes: [ui] }
  broccoli-better-accessibility: { stages: [design, verify], scopes: [ui] }
  broccoli-api: { stages: [design], scopes: [api] }
`);
	put(".agents/skills/broccoli-tailwind-design-system/SKILL.md", "Full token guidance");
	put(".agents/skills/broccoli-better-accessibility/SKILL.md", "Full keyboard guidance");
	put(".agents/skills/broccoli-layout/SKILL.md", "Layout");
	put(".agents/skills/broccoli-test/SKILL.md", "Testing");
	put("changes/home/proposal.md", "Home");
	put("changes/home/design.md", "Keyboard");
	put("changes/other/proposal.md", "Unrelated");
	const state = {
		change: "home", stage: "design", goal: "Build home", scope: ["ui"],
		scenarios: ["Keyboard"], history: [{ result: "Hidden transcript" }],
	};
	const handoff = {
		change: state.change, goal: state.goal, stage: state.stage, status: "active",
		attempt: 1, revision: "base", last: "Hidden transcript",
		context: { content: { lessons: [], guides: ["Unrelated"] } },
	};
	return { cwd, state, handoff, role: "architect", put };
}

test("reconstruct current contract and decisions without transcripts or unrelated skills", t => {
	const args = fixture(t);
	const card = buildCard({ ...args, probe: "B", records: [{
		stage: "requirements", summary: "Registration link", evidence: ["Accepted"], artifacts: [],
	}] });
	assert.equal(card.inputs[0].summary, "Registration link");
	assert.deepEqual(card.skills, [".agents/skills/broccoli-layout/SKILL.md",
		".agents/skills/broccoli-tailwind-design-system/SKILL.md",
		".agents/skills/broccoli-better-accessibility/SKILL.md"]);
	assert.ok(card.instructions.includes("Full token guidance"));
	assert.ok(card.instructions.includes("Full keyboard guidance"));
	assert.deepEqual(card.documents.map(a => a.path), [
		"changes/home/proposal.md", "changes/home/design.md",
	]);
	assert.match(card.instructions.join(" "), /Read-only alternative/);
	assert.match(card.instructions.join(" "), /--ds/);
	assert.doesNotMatch(JSON.stringify(card), /Hidden transcript|Unrelated|other\/proposal/);
	assert.throws(() => buildCard({ ...args, handoff: { ...args.handoff, stale: true } }), /Stale/);
	assert.throws(() => buildCard({ ...args, handoff: { ...args.handoff, stage: "verify" } }), /Stale/);
	assert.throws(() => buildCard({ ...args, probe: "x".repeat(65536) }), /64 KiB/);
});

test("only a newer accepted artifact can replace a required digest", t => {
	const args = fixture(t);
	const paths = ["notes.md"];
	args.put(paths[0], "draft");
	const record = { stage: "requirements", summary: "Draft", evidence: ["OK"], artifacts: snapshot(args.cwd, paths) };
	args.put(paths[0], "approved");
	assert.throws(() => buildCard({ ...args, records: [record] }), /Stale artifact/);
	const revised = { ...record, summary: "Revised", artifacts: snapshot(args.cwd, paths) };
	const card = buildCard({ ...args, records: [record, revised] });
	assert.deepEqual(card.artifacts, revised.artifacts);
	assert.equal(card.inputs.length, 1);
	assert.equal(card.inputs[0].summary, "Revised");
	rmSync(join(args.cwd, paths[0]));
	assert.throws(() => buildCard({ ...args, records: [revised] }), /Missing/);
});

test("hide peer verdicts from independent verification", t => {
	const args = fixture(t);
	args.state.stage = args.handoff.stage = "verify";
	const card = buildCard({ ...args, role: "qa", records: [
		{ stage: "implement", summary: "Candidate", evidence: ["Local tests"], artifacts: [] },
		{ stage: "verify", summary: "Peer verdict", evidence: ["Peer verdict"], artifacts: [] },
	] });
	assert.doesNotMatch(JSON.stringify(card), /Peer verdict/);
	assert.equal(card.inputs[0].summary, "Candidate");
	assert.deepEqual(card.skills, [".agents/skills/broccoli-test/SKILL.md", ".agents/skills/broccoli-tailwind-design-system/SKILL.md", ".agents/skills/broccoli-better-accessibility/SKILL.md"]);
	assert.deepEqual(card.criteria, ["Keyboard"]);
});

test("snapshot rejects unsafe or oversized paths, including indirect links", t => {
	const { cwd, put } = fixture(t);
	put("private/linked", "body");
	put("private/valid", "ordinary");
	put("private/blob", "x".repeat(262145));
	put(".work/status", "private");
	put(".env.local", "private");
	linkSync(join(cwd, "private/linked"), join(cwd, "alias"));
	symlinkSync("private", join(cwd, "symlink"));
	for (const path of ["../out", "/tmp/file", "private/linked", "alias", "symlink/valid", ".work/status", ".env.local", "private/blob"])
		assert.throws(() => snapshot(cwd, [path]), /unsafe artifact/);
});
