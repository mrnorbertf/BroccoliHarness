import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, linkSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { plan, knowledgeIndex } from "../.agents/scripts/plan.mjs";
import { commitFixture, fixture, benchmark } from "../scripts/knowledge-benchmark.mjs";

const registry = ".agents/skill-sources.yaml";
const marker = "DO_NOT_RETAIN_FIXTURE";
const skill = ".agents/skills/broccoli-axum-development";
const reference = skill + "/references/invoice.md";
const request = { goal: "Add invoice", scope: "api", files: ["src/invoice.rs"] };

function compare(index, input) {
	const expected = plan(input);
	const actual = plan(input, index);
	assert.deepEqual(actual, expected);
	assert.ok(!JSON.stringify([index.entry, actual]).includes(marker));
	return actual;
}

function setup(t) {
	const { root, cleanup } = fixture();
	t.after(cleanup);
	const put = (file, body) => {
		mkdirSync(join(root, file, ".."), { recursive: true });
		writeFileSync(join(root, file), body);
	};
	put(reference, "Invoice reference");
	put("src/AGENTS.md", "Invoice guide");
	put("src/invoice.rs", "Invoice ".repeat(50));
	put("docs/invoice.md", "Invoice notes");
	put("docs/invoice-private.md", marker);
	put("docs/invoice-secretless.md", marker);
	put("docs/invoice-other.md", "password=" + marker);
	put(".work/feedback.jsonl", marker);
	put("tests/example.rs", "evidence");
	const hash = createHash("sha256").update("evidence").digest("hex").slice(0, 16);
	put("docs/operations.md", Array.from({ length: 5 }, (_, i) =>
		`- Reviewed lesson · api · Check invoice number ${i} · tests/example.rs#L1 · ${hash}`).join("\n"));
	return { root, put };
}

test("[project-knowledge-index] Compare knowledge through the real planner", t => {
	const { root, put } = setup(t);
	const index = knowledgeIndex(root);
	const first = compare(index, { root, ...request });
	assert.ok(first.skills.includes(skill + "/SKILL.md"));
	assert.ok(!first.skills.some(path => path.includes("react")));
	assert.equal(first.sources.filter(s => s.excerpt.startsWith("- Reviewed")).length, 4);
	assert.ok(first.sources.some(s => s.excerpt.length === 240));
	assert.ok(first.sources.some(s => s.path === reference));
	const entry = index.entry;
	assert.ok(entry);
	const research = compare(index, { root, ...request, goal: "Study invoice", route: "research" });
	assert.equal(index.entry, entry);
	assert.ok(!research.skills.includes(skill + "/SKILL.md"));
	for (let i = 0; i < 12; i++) put("docs/invoice-" + i + ".md", "Invoice details");
	assert.equal(compare(index, { root, ...request }).sources.length, 10);
	const ai = compare(index, { root, goal: "Add assistant", scope: "mcp" });
	assert.ok(ai.skills[0].includes("broccoli-ai"));
	assert.deepEqual(ai.stageSkills.deliver, []);
	assert.notEqual(index.entry, entry);
	put("DESIGN.md", "Example design guide");
	assert.ok(compare(index, { root, goal: "Add panel", scope: "ui" }).sources.some(s => s.path === "DESIGN.md"));
	assert.ok(plan(request).skills.length);
});

test("[project-knowledge-index] Repeat planning after project or access changes", t => {
	const { root, put } = setup(t);
	const index = knowledgeIndex(root);
	const run = () => compare(index, { root, ...request });
	const path = file => join(root, file);
	const text = readFileSync(path(registry), "utf8");
	run();
	const first = index.entry;
	put(reference, "Invoice revised");
	put("src/AGENTS.md", "Invoice revised guide");
	put("tests/example.rs", "changed");
	const changed = run();
	assert.ok(changed.sources.some(s => s.excerpt === "Invoice revised"));
	assert.ok(!changed.sources.some(s => s.excerpt.startsWith("- Reviewed")));
	rmSync(path(reference));
	rmSync(path("src/AGENTS.md"));
	assert.ok(!run().sources.some(s => s.path === reference));
	put(reference, "Invoice new");
	assert.ok(run().sources.some(s => s.path === reference));
	linkSync(path(reference), path("linked"));
	assert.ok(!run().sources.some(s => s.path === reference));
	rmSync(path("linked"));
	rmSync(path(skill + "/SKILL.md"));
	symlinkSync(path(reference), path(skill + "/SKILL.md"));
	assert.ok(!run().skills.includes(skill + "/SKILL.md"));
	assert.equal(index.entry, first);
	put(registry, text.replace("broccoli-rust-patterns:", "broccoli-other:") + "\n# " + marker);
	run();
	assert.equal(index.entry, undefined);
	put(registry, text + "\n# " + marker);
	run();
	assert.ok(index.entry && index.entry !== first);
	const edited = index.entry;
	commitFixture(root);
	run();
	assert.notEqual(index.entry, edited);
	compare(index, { root: setup(t).root, ...request });
	assert.equal(index.entry, undefined);
	run();
	put(registry, "skills: [");
	assert.throws(() => plan({ root, ...request }));
	assert.throws(() => plan({ root, ...request }, index));
	assert.equal(index.entry, undefined);
	put(registry, text);
	run();
	if (process.getuid() !== 0) {
		chmodSync(path(registry), 0);
		assert.throws(() => plan({ root, ...request }, index), { code: "EACCES" });
		assert.equal(index.entry, undefined);
		chmodSync(path(registry), 0o600);
		run();
	}
	rmSync(path(registry));
	assert.deepEqual(run().skills, []);
	assert.equal(index.entry, undefined);
	symlinkSync(path(reference), path(registry));
	run();
	assert.equal(index.entry, undefined);
	rmSync(path(registry));
	put(registry, text);
	rmSync(path(".git"), { recursive: true });
	run();
	assert.equal(index.entry, undefined);
});

test("[project-knowledge-index] Evaluate adoption with reproducible measurements", t => {
	const { root, put } = setup(t);
	put(registry, readFileSync(join(root, registry), "utf8") + "\n# " + marker);
	const report = benchmark(root, 3);
	assert.equal(report.samples.length, 3);
	assert.equal(report.parity, true);
	assert.ok(!JSON.stringify(report).includes(marker));
});

test("Index trust stays with the original checkout and failed plans discard entries", t => {
	const host = setup(t).root;
	const first = setup(t).root;
	const other = setup(t).root;
	const root = join(host, "checkout");
	const missing = knowledgeIndex(root);
	symlinkSync(first, root);
	const input = { root, ...request };
	compare(missing, input);
	assert.equal(missing.entry, undefined);
	const index = knowledgeIndex(root);
	compare(index, input);
	assert.ok(index.entry);
	assert.throws(() => plan({ ...input, goal: "" }, index), /Expected a goal/);
	assert.equal(index.entry, undefined);
	compare(index, input);
	if (process.getuid() !== 0) {
		const guide = join(first, "docs/operations.md");
		chmodSync(guide, 0);
		assert.throws(() => plan(input, index), { code: "EACCES" });
		assert.equal(index.entry, undefined);
		chmodSync(guide, 0o600);
		compare(index, input);
	}
	assert.ok(index.entry);
	rmSync(root);
	symlinkSync(other, root);
	const sentinel = join(host, "invoked");
	const git = join(host, "git");
	writeFileSync(git, '#!/bin/sh\necho invoked > "' + sentinel + '"\n', { mode: 0o755 });
	const path = process.env.PATH;
	try {
		process.env.PATH = host + ":" + path;
		compare(index, input);
		assert.equal(index.entry, undefined);
		assert.throws(() => readFileSync(sentinel), { code: "ENOENT" });
	} finally {
		process.env.PATH = path;
	}
});

test("Fixture skips nested links and isolates registry writes and Git state", t => {
	const external = setup(t).root;
	const source = setup(t).root;
	const ref = readFileSync(join(external, ".git/HEAD"), "utf8").trim().slice(5);
	const head = () => readFileSync(join(external, ".git", ref), "utf8");
	const before = head();
	const outside = join(external, registry);
	const original = readFileSync(outside, "utf8");
	symlinkSync(outside, join(source, "docs/redirect.md"));
	const env = process.env;
	try {
		process.env = { ...env, GIT_DIR: join(external, ".git"), GIT_WORK_TREE: external,
			GIT_INDEX_FILE: join(external, "foreign-index") };
		const { root, cleanup } = fixture(source);
		t.after(cleanup);
		commitFixture(root);
		assert.equal(existsSync(join(root, "docs/redirect.md")), false);
		assert.equal(head(), before);
		assert.equal(existsSync(join(external, "foreign-index")), false);
		rmSync(join(root, registry));
		symlinkSync(outside, join(root, registry));
		assert.throws(() => benchmark(root), /Unsafe fixture registry/);
		assert.equal(readFileSync(outside, "utf8"), original);
		assert.throws(() => fixture(root), /Unsafe fixture input/);
		rmSync(join(source, ".agents"), { recursive: true });
		symlinkSync(join(external, ".agents"), join(source, ".agents"));
		assert.throws(() => fixture(source), /Unsafe fixture input/);
	} finally {
		process.env = env;
	}
});
