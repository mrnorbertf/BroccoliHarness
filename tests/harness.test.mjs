import { titleFixture } from "./title-fixture.mjs";
import { design, observations, review } from "./ui-fixture.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	appendFileSync,
	existsSync,
	mkdtempSync,
	mkdirSync,
	readdirSync,
	readFileSync,
	rmSync,
	symlinkSync,
	utimesSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import test from "node:test";
import { parse } from "yaml";
import { loadProfile, plan } from "../.agents/scripts/profile.mjs";

const read = (path) => readFileSync(path, "utf8");
const cli = resolve("scripts/broccoli.mjs");
const runner = resolve(".agents/scripts/workflow.mjs");
const feedback = resolve(".agents/scripts/feedback.mjs");
const feedbackLog = (cwd) => join(cwd, ".work/feedback.jsonl");
const feedbackRecords = (cwd) =>
	read(feedbackLog(cwd)).trim().split("\n").map((line) => JSON.parse(line));
const scratch = (t) => {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-test-"));
	t.after(() => rmSync(dir, { force: true, recursive: true }));
	return dir;
};
function execute(cwd, file, args, success = true) {
	const result = spawnSync(process.execPath, [file, ...args], {
		cwd,
		encoding: "utf8",
	});
	assert.equal(result.status, success ? 0 : 1, result.stderr + result.stdout);
	return result;
}

test("profile resolves the complete ordered graph without duplicates", () => {
	assert.deepEqual(loadProfile("examples/minimal.yaml").result.modules, []);
	const pilot = loadProfile("examples/reading-list.yaml").result;
	assert.equal(pilot.compute, "local_first");
	assert.ok(pilot.implied.includes("rbac"));
	const catalog = parse(read(".agents/modules.yaml"));
	const graph = { ...catalog.modules, ...catalog.ai };
	const flags = (obj) =>
		Object.fromEntries(Object.keys(obj).map((k) => [k, true]));
	const ai = flags(catalog.ai);
	for (const key of ["telegram", "mcp_client", "mcp_server"]) delete ai[key];
	const { modules } = plan({
		product: "all",
		modules: flags(catalog.modules),
		ai: {
			enabled: true,
			...ai,
			bots: ["telegram"],
			mcp: { client: true, server: true },
		},
	});
	assert.equal(modules.length, Object.keys(graph).length);
	for (const [name, needs] of Object.entries(graph)) {
		assert.ok(modules.includes(name));
		for (const dep of needs)
			assert.ok(modules.indexOf(dep) < modules.indexOf(name));
	}
});

test("profiles reject conflicting dependencies and malformed options", () => {
	const config = {
		product: "pilot",
		modules: { storage: false },
		ai: { enabled: true, rag: true },
	};
	assert.throws(() => plan(config), /rag → content_ingestion → storage/);
	for (const input of [
		{ ai: { enabled: false, agents: true } },
		{ ai: { enabled: true, compute: "upload" } },
		{ modules: { auth: "false" } },
		{ modules: { billing: true, auth: false } },
		{ platforms: { web: false } },
		{ harness: { icm: false } },
		{ ai: { enabled: true, bots: ["unknown"] } },
		{ infrastructure: { profile: "other" } },
		{ module: {} },
		{ product: "../escape" },
		{ product: "foo\nbar" },
		{ product: 1 },
		{ ai: null },
	])
		assert.throws(() => plan({ product: "demo", ...input }));
});

test("invalid inputs and existing destinations are never overwritten", (t) => {
	const cwd = scratch(t);
	writeFileSync(join(cwd, "bad.yaml"), "product: a\nproduct: b\n");
	execute(cwd, cli, ["create", "--config", "bad.yaml", "--out", "new"], false);
	assert.ok(!existsSync(join(cwd, "new")));
	execute(cwd, cli, ["create", "../escape"], false);
	execute(cwd, cli, ["create", "demo", "--out", "."], false);
	assert.deepEqual(readdirSync(cwd), ["bad.yaml"]);
});

function checkLinks(path) {
	const links = read(path).replace(/```[^]*?```|`[^`\n]+`/g, "").matchAll(/(?:\]\(|\bsrc(?:set)?=")([^")]+)/g);
	for (const [, link] of links) {
		if (/^https?:/.test(link)) continue;
		const [file, anchor] = link.split("#");
		const target = file ? resolve(dirname(path), file) : path;
		assert.ok(existsSync(target), `${path} → ${link}`);
		if (!anchor || !target.endsWith(".md")) continue;
		// Local links use simple, unique Markdown headings.
		const headings = [...read(target).matchAll(/^#{1,6} (.+)$/gm)];
		assert.ok(
			headings.some(([, title]) =>
				title.toLowerCase().replace(/[^\w -]/g, "").replaceAll(" ", "-") === anchor),
			`${path} → ${link}`,
		);
	}
}

test("product agent guidance travels with the starter independently of AI activation", (t) => {
	const cwd = scratch(t);
	writeFileSync(join(cwd, "agent.yaml"), "product: reading-list\nai: { enabled: true, agents: true }\n");
	for (const [dir, input] of [
		["plain", ["reading-list"]],
		["agent", ["--config", "agent.yaml"]],
		["full", ["--config", resolve("examples/reading-list.yaml")]],
	]) {
		execute(cwd, cli, ["create", ...input, "--out", dir]);
		const root = join(cwd, dir);
		for (const guide of ["docs/product-agents.md", "docs/product-agent-experience.md"]) {
			assert.equal(read(join(root, guide)), read(guide));
			checkLinks(join(root, guide));
		}
		const aiSkill = ".agents/skills/broccoli-ai/SKILL.md";
		const instructions = read(join(root, aiSkill));
		assert.equal(instructions, read(aiSkill));
		assert.match(instructions, /product-agents\.md#evidence-for-a-task\)/);
		for (const entry of ["docs/project-profile.md", aiSkill]) {
			assert.match(read(join(root, entry)), /\]\((?:\.\.\/)*(?:docs\/)?product-agents\.md[#)]/);
			checkLinks(join(root, entry));
		}
		if (dir === "plain") continue;
		for (const file of ["openapi.json", "Cargo.lock", "pnpm-lock.yaml", "apps/backend/Cargo.toml", "apps/web/package.json"])
			assert.equal(read(join(root, file)), read(join(cwd, "plain", file)), file);
	}
});

test("skills, role references and local links survive generation", (t) => {
	const cwd = scratch(t);
	execute(cwd, cli, [
		"create",
		"--config",
		resolve("examples/reading-list.yaml"),
		"--out",
		"copy",
	]);
	const product = join(cwd, "copy");
	assert.ok(!existsSync(join(product, "vendor/skills")));
	const adapted = Object.keys(parse(read(".agents/skill-sources.yaml")).skills);
	for (const dir of [".", product]) {
		const skills = join(dir, ".agents/skills");
		const names = readdirSync(skills);
		const core = ["ai", "change", "handoff", "module", "release", "roadmap", "verify"];
		if (dir === ".") core.push("create", "adopt");
		for (const id of [...core.map((name) => `broccoli-${name}`), ...adapted])
			assert.ok(names.includes(id), `Missing skill: ${id}`);
		for (const name of names) {
			const source = read(join(skills, name, "SKILL.md"));
			const prompt = read(join(skills, name, "agents/openai.yaml"));
			assert.doesNotMatch(source + prompt, /\p{Script=Cyrillic}/u, name);
			const meta = parse(source.split("---")[1]);
			assert.equal(meta.name, name);
			assert.ok(meta.description);
			const ui = parse(prompt);
			assert.ok(ui.interface.default_prompt.includes(`$${name}`));
		}
		for (const section of ["docs", ".agents"]) {
			const base = join(dir, section);
			for (const file of readdirSync(base, { recursive: true }))
				if (file.endsWith(".md")) checkLinks(join(base, file));
		}
		checkLinks(join(dir, "README.md"));
		checkLinks(join(dir, "AGENTS.md"));
		checkLinks(join(dir, "ROADMAP.md"));
		execute(dir, runner, ["check"]);
	}
	assert.equal(
		read(join(product, ".agents/VERSION")).trim(),
		JSON.parse(read("package.json")).version,
	);
	assert.equal(
		loadProfile(join(product, "broccoli.yaml")).result.product,
		"reading-list",
	);
	assert.ok(!existsSync(join(product, ".agents/skills/broccoli-create")));
	assert.ok(!existsSync(join(product, ".agents/skills/broccoli-adopt")));
	assert.ok(!existsSync(join(product, "target")));
	assert.ok(!existsSync(join(product, ".agents/dashboard/dist")));
	assert.ok(!existsSync(join(product, "node_modules")));
	for (const file of read("templates/files.txt").trim().split("\n")) {
		const content = read(join(product, file));
		assert.ok(!content.includes("__PRODUCT__"));
		assert.doesNotMatch(content, /\p{Script=Cyrillic}/u, file);
	}
});

function fixture(t) {
	const dir = scratch(t);
	execute(dir, cli, ["create", "pilot"]);
	const cwd = join(dir, "pilot");
	const run = (...args) => execute(cwd, runner, args);
	const reject = (...args) => execute(cwd, runner, args, false);
	const state = () => parse(read(join(cwd, ".work/demo.yaml")));
	return { cwd, run, reject, state };
}

test("generated agents inherit isolated Chromium defaults and explicit Chrome opt-in", (t) => {
	const { cwd } = fixture(t);
	const rules = (dir) =>
		read(join(dir, "AGENTS.md"))
			.split("## Agent browser\n")[1]
			?.split("\n## ")[0];
	const defaults = rules(".");
	assert.match(defaults, /headless Chromium/);
	assert.match(defaults, /user's Chrome only on explicit request for the current task/);
	assert.equal(rules(cwd), defaults);
	assert.equal(read(join(cwd, "CLAUDE.md")).trim(), "@AGENTS.md");
	const context = read(join(cwd, ".agents/CONTEXT.md"));
	assert.match(context, /## Agent browser/);
	assert.match(context, /--headed/);
	assert.ok(existsSync(join(cwd, "e2e/browser-isolation.spec.ts")));
});

test("research completes without implementation and resumes at the relevant stage", (t) => {
	const { run, reject, state } = fixture(t);
	reject("start", "../bad", "feature", "goal");
	run("start", "demo", "research", "question");
	reject("start", "demo", "feature", "duplicate");
	reject("back", "demo", "findings", "skip");
	for (const step of ["discovery", "collect", "compare", "findings"]) {
		assert.equal(state().stage, step);
		run("pass", "demo", `observed ${step}`);
	}
	assert.equal(state().status, "done");
	run("back", "demo", "collect", "source changed");
	assert.equal(state().stage, "collect");
	assert.equal(state().status, "active");
});

test("failure blocks delivery, retry succeeds, changed working files invalidate evidence", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	assert.equal(spawnSync("git", ["init", "-q"], { cwd }).status, 0);
	// The synthetic package has no workspace dependencies. Avoid pnpm rewriting the product lockfile.
	writeFileSync(join(cwd, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	const writeCheck = (source) =>
		writeFileSync(
			join(cwd, "package.json"),
			JSON.stringify({
				private: true,
				scripts: { "check:ci": `node -e ${JSON.stringify(source)}` },
			}),
		);
	writeCheck("console.log('fixture-private-output'); process.exit(1)");
	run("start", "demo", "bugfix", "fix");
	run("block", "demo", "missing data");
	reject("pass", "demo", "skip");
	run("resume", "demo", "fixture available");
	for (const step of ["diagnose", "design", "implement"]) {
		assert.equal(state().stage, step);
		run("pass", "demo", `evidence for ${step}`);
	}
	reject("pass", "demo", "skip checks");
	reject("verify", "demo", "fixture-private-note");
	assert.equal(state().status, "blocked");
	assert.equal(state().stage, "verify");
	reject("verify", "demo", "still blocked");
	writeCheck("require('node:fs').writeFileSync('changed-by-check.txt', 'changed')");
	run("resume", "demo", "retry with a changing check");
	reject("verify", "demo", "candidate changed");
	assert.equal(state().status, "blocked");
	writeCheck("process.exit(0)");
	run("resume", "demo", "repaired");
	run("verify", "demo", "retry");
	assert.equal(state().stage, "deliver");
	writeFileSync(join(cwd, "README.md"), "new change");
	reject("pass", "demo", "stale candidate");
	run("back", "demo", "verify", "recheck");
	run("verify", "demo", "updated");
	run("pass", "demo", "report");
	assert.equal(state().status, "done");
	assert.equal(state().history.filter((x) => x.action === "verify").length, 4);
	const records = feedbackRecords(cwd);
	assert.deepEqual(records.map(({ pattern }) => pattern), [
		"workflow.block",
		"workflow.resume",
		"verify.failed",
		"workflow.resume",
		"verify.changed",
		"workflow.resume",
		"verify.passed",
		"workflow.back",
		"verify.passed",
		"workflow.done",
	]);
	for (const record of records) {
		assert.equal(record.task, "demo");
		assert.equal(record.version, read(join(cwd, ".agents/VERSION")).trim());
		assert.ok(record.stage);
	}
	assert.doesNotMatch(read(feedbackLog(cwd)), /fixture-private|still blocked/);
});

test("feedback reports group repeat observations across tasks without rewriting the log", (t) => {
	const { cwd, run } = fixture(t);
	const log = feedbackLog(cwd);
	for (const command of ["report", "review"]) execute(cwd, feedback, [command]);
	assert.ok(!existsSync(log));
	const args = ["correction", "setup.discover", "Mention the setup command."];
	execute(cwd, feedback, ["add", "missing", ...args], false);
	assert.ok(!existsSync(log));
	for (const task of ["demo", "another"]) run("start", task, "research", "compare");
	execute(cwd, feedback, ["add", "demo", "unknown", ...args.slice(1)], false);
	execute(cwd, feedback, ["add", "demo", ...args.slice(0, 2), "Two\nlines"], false);
	execute(cwd, feedback, ["add", "demo", ...args]);
	execute(cwd, feedback, [
		"add", "demo", ...args.slice(0, 2), "Show setup before verify.",
	]);
	execute(cwd, feedback, ["add", "another", ...args]);
	for (const step of ["plan", "write", "verify", "deliver"]) {
		execute(cwd, feedback, [
			"add", "demo", "correction", "notes.one-task", `Clarify the ${step} step.`,
		]);
	}
	const notes = feedbackRecords(cwd);
	assert.equal(notes.length, 7);
	assert.ok(notes.every((record) => record.category === "correction"));
	appendFileSync(log, [
		JSON.stringify(notes[0]),
		JSON.stringify({ ...notes[0], source: "synthetic", pattern: "trial.control" }),
		"fixture-private-malformed",
		"",
	].join("\n"));
	const before = read(log);
	for (const command of ["report", "review"]) {
		const { stdout, stderr } = execute(cwd, feedback, [command]);
		const group = stdout.split("\n").find((line) => line.includes("setup.discover"));
		assert.ok(group, stdout);
		assert.match(group, /3 (?:occurrences?|events?|records?|observations?)\b/i);
		assert.match(group, /2 (?:distinct |affected )?tasks?\b/i);
		assert.match(stderr, /malformed|invalid|skipped/i);
		assert.doesNotMatch(stdout + stderr, /fixture-private-malformed|trial\.control/);
		if (command === "review" && stdout.includes("notes.one-task")) {
			assert.ok(stdout.indexOf("setup.discover") < stdout.indexOf("notes.one-task"));
		}
	}
	assert.equal(read(log), before);
});

test("feedback storage failure preserves workflow status and does not follow the log link", (t) => {
	const { cwd, run, state } = fixture(t);
	const target = join(cwd, "private.txt");
	writeFileSync(target, "fixture-private-target");
	run("start", "demo", "research", "fixture");
	symlinkSync(target, feedbackLog(cwd));
	const { stderr } = run("block", "demo", "missing data");
	assert.equal(state().status, "blocked");
	assert.match(stderr, /feedback/i);
	execute(cwd, feedback, ["add", "demo", "correction", "setup.discover", "Use setup."], false);
	const report = execute(cwd, feedback, ["report"], false);
	assert.doesNotMatch(report.stdout + report.stderr, /fixture-private-target/);
	assert.equal(read(target), "fixture-private-target");
});

test("feedback after an interrupted append stays readable", (t) => {
	const { cwd, run } = fixture(t);
	run("start", "demo", "research", "fixture");
	writeFileSync(feedbackLog(cwd), '{"task":"unfinished');
	run("block", "demo", "missing data");
	const { stdout, stderr } = execute(cwd, feedback, ["review"]);
	assert.match(stdout, /workflow\.block/);
	assert.match(stderr, /Skipped invalid feedback records: 1/);
});

test("feature captures requirements, improvement captures baseline", (t) => {
	for (const [name, expected] of [
		["feature", "requirements"],
		["improvement", "baseline"],
	]) {
		const { run, reject, state } = fixture(t);
		run("start", "demo", name, "user journey");
		reject("pass", "demo", "");
		run("pass", "demo", "discovery findings");
		assert.equal(state().stage, expected);
		assert.ok(run("status", "demo").stdout.includes(state().next));
		run("pass", "demo", "recorded");
		assert.equal(state().stage, "design");
	}
});

test("Auto recommends substantive delegation on start and resume without changing Team or Solo", (t) => {
	const { run, reject } = fixture(t);
	reject("start", "demo", "feature", "goal", "--size", "huge");
	reject("start", "demo", "feature", "goal", "--mode", "solo", "--size", "large");
	assert.match(run("start", "demo", "feature", "goal").stdout, /auto · medium.*delegate a substantive task/);
	assert.match(run("pass", "demo", "scope").stdout, /delegate to broccoli_analyst/);
	assert.match(run("start", "wide", "feature", "goal", "--size", "large").stdout, /independent verification/);
	run("work", "wide", "lead", "analyst", "local");
	run("finish", "wide", "lead", "done");
	assert.match(run("status", "wide").stdout, /0\/2 specialist results/);
	run("work", "wide", "specialist", "analyst", "independent");
	run("finish", "wide", "specialist", "done");
	assert.match(run("status", "wide").stdout, /1\/2 specialist results/);
	assert.match(run("start", "tiny", "feature", "goal", "--size", "small").stdout, /lead handles focused work/);
});

test("Auto supports concurrent assignments and legacy tasks, Solo stays on lead", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	reject("start", "demo", "feature", "goal", "--mode", "other");
	run("start", "demo", "feature", "goal");
	assert.equal(state().mode, "auto");
	const legacy = state();
	delete legacy.mode;
	writeFileSync(join(cwd, ".work/demo.yaml"), JSON.stringify(legacy));
	run("work", "demo", "lead", "lead", "scope");
	run("work", "demo", "one", "analyst", "check A");
	run("work", "demo", "two", "reviewer", "check B");
	reject("work", "demo", "two", "qa", "wrong role");
	run("finish", "demo", "two", "ok");
	reject("pass", "demo", "one still running");
	run("cancel", "demo", "one", "no longer needed");
	reject("pass", "demo", "lead still working");
	run("finish", "demo", "lead", "done");
	run("pass", "demo", "reviewed");
	assert.equal(state().mode, "auto");
	reject("finish", "demo", "one", "late result");
	run("start", "single", "research", "question", "--mode", "solo");
	reject("work", "single", "one", "analyst", "forbidden");
	assert.match(run("work", "single", "lead", "analyst", "research").stdout, /open lead assignment/);
	reject("pass", "single", "lead still working");
	run("finish", "single", "lead", "done");
	run("pass", "single", "scope");
});

test("Team requires fresh specialist evidence on every visit", (t) => {
	const { run, reject } = fixture(t);
	run("start", "demo", "feature", "goal", "--mode", "team");
	run("pass", "demo", "scope");
	reject("pass", "demo", "missing worker");
	run("work", "demo", "lead", "analyst", "prepare");
	run("finish", "demo", "lead", "only lead");
	reject("pass", "demo", "missing worker");
	run("work", "demo", "worker", "analyst", "requirements");
	run("finish", "demo", "worker", "scenarios");
	run("pass", "demo", "ready");
	run("back", "demo", "requirements", "scope changed");
	reject("pass", "demo", "stale evidence");
	run("block", "demo", "no workers");
	reject("work", "demo", "b", "analyst", "while blocked");
	run("resume", "demo", "available");
	run("work", "demo", "b", "analyst", "scope");
	run("cancel", "demo", "b", "interrupted");
	reject("pass", "demo", "cancelled");
});

function uiDocuments(cwd) {
	const dir = join(cwd, "changes/demo");
	mkdirSync(dir,{recursive:true});
	writeFileSync(join(dir,"proposal.md"),"## Goal\nUsable form\n## Why\nMissing labels\n## Approach\nVisible labels");
	writeFileSync(join(dir,"design.md"),"[Proposal](proposal.md)\nUse native controls.");
	writeFileSync(join(dir,"ux.md"),"[Proposal](proposal.md) [Design](design.md)\nKeyboard focus.");
}

test("[ui-review] Reject superficial UI evidence", async () => {
	const { validateRecord } = await import("../.agents/scripts/ui-review.mjs");
	for (const key of Object.keys(observations))
		assert.throws(() => validateRecord("verify", JSON.stringify({ ...observations, [key]: undefined })));
	for (const key of Object.keys(JSON.parse(design)))
		assert.throws(() => validateRecord("design", JSON.stringify({ ...JSON.parse(design), [key]: undefined })));
});

test("[ui-review] Accept reviewed UI", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	// This mock check must not trigger dependency resolution and change the candidate.
	writeFileSync(join(cwd, "pnpm-workspace.yaml"), "verifyDepsBeforeRun: false\n");
	writeFileSync(
		join(cwd, "package.json"),
		JSON.stringify({ scripts: { "check:ci": "node title-ci.mjs" } }),
	);
	titleFixture(cwd, 'test("[demo] Both browser captures exist", async () => { const fs = await import("node:fs"); for (const width of ["narrow","wide"]) assert.ok(fs.statSync(".work/ui-review/demo/tasks-success-"+width+".png").size > 0); });');
	run("start", "demo", "bugfix", "layout", "--scope", "ui");
	run("pass", "demo", "diagnosed");
	assert.match(reject("pass", "demo", "plan").stderr, /--ds/);
	reject("pass", "demo", "plan", "--ds", " ");
	uiDocuments(cwd);
	reject("pass", "demo", "plan", "--ds", "ok");
	run("pass", "demo", "plan", "--ds", design);
	assert.equal(state().history.at(-1).ds, design);
	run("pass", "demo", "implemented");
	assert.match(reject("verify", "demo", "CI only").stderr, /--ds/);
	reject("verify", "demo", "CI", "--ds", "Playwright passed", "--manual", "Observed focus");
	assert.match(reject("verify", "demo", "CI", "--ds", JSON.stringify(observations)).stderr, /Missing or stale UI browser capture/);
	const ds = review(cwd, "demo");
	const narrow = join(cwd, ".work/ui-review/demo/tasks-initial-narrow.png");
	const wide = join(cwd, ".work/ui-review/demo/tasks-initial-wide.png");
	const narrowCapture = readFileSync(narrow);
	writeFileSync(narrow, readFileSync(wide));
	assert.match(reject("verify", "demo", "CI", "--ds", ds).stderr, /Wrong viewport.*narrow\.png/);
	writeFileSync(narrow, narrowCapture);
	const stale = new Date(Date.parse(state().history.at(-1).at) - 60_000);
	utimesSync(narrow, stale, stale);
	assert.match(reject("verify", "demo", "CI", "--ds", ds).stderr, /Recapture stale UI screenshot.*narrow\.png/);
	review(cwd, "demo");
	const report = JSON.parse(ds);
	reject("verify", "demo", "CI", "--ds", JSON.stringify({ ...report, verdict: "fail" }));
	for (const invalid of [{ accessibilityAudit: "pass" }, { mechanismResult: "" }, { webAudit: "" }, { actual: "" }, { narrow: "" }, { recovery: "" }, { contrast: "" }, { reviewed: "0".repeat(64) }])
		reject("verify", "demo", "CI", "--ds", JSON.stringify({ ...report, surfaces: [{ ...report.surfaces[0], ...invalid }] }));
	run("verify", "demo", "CI", "--ds", ds, "--manual", "Fixture control retained focus");
	const archive = join(cwd, ".work/reports/demo");
	for (const shot of state().history.at(-1).screenshots) {
		const file = "review-" + shot.sha256 + ".png";
		assert.ok(read(join(archive, "report.md")).includes(file));
		assert.deepEqual(readFileSync(join(archive, file)), readFileSync(join(cwd, shot.file)));
	}
	writeFileSync(wide, "changed");
	assert.match(reject("pass", "demo", "ship").stderr, /wide.png/);
	run("back", "demo", "design", "scope changed");
	reject("pass", "demo", "old plan");
});

test("UI changes in tools or product require DS even with omitted scope", (t) => {
	for (const file of [
		".agents/dashboard/src/dashboard.jsx",
		"apps/web/src/style.css",
	]) {
		const { cwd, run, reject, state } = fixture(t);
		run("start", "demo", "bugfix", "fix");
		run("pass", "demo", "diagnosed");
		run("pass", "demo", "initial plan");
		writeFileSync(join(cwd, file), "changed");
		assert.match(reject("pass", "demo", "skip").stderr, /back demo design/);
		run("back", "demo", "design", "UI changed");
		uiDocuments(cwd);
		run("pass", "demo", "updated", "--ds", design);
		assert.ok(state().scope.includes("ui"));
		run("pass", "demo", "implemented");
	}
});

test("UI research records a design reference at findings", (t) => {
	const { run, reject, state } = fixture(t);
	run("start", "demo", "research", "controls", "--scope", "ui");
	for (const stage of ["discovery", "collect", "compare"]) {
		assert.match(
			run("pass", "demo", stage).stdout,
			/broccoli-tailwind-design-system/,
		);
	}
	assert.match(reject("pass", "demo", "findings").stderr, /--ds/);
	run("pass", "demo", "findings", "--ds", design);
	assert.equal(state().status, "done");
});

test("workflow report shows outcomes and treats checkpoint prose as text", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	run("start", "demo", "research", "Compare options");
	run("work", "demo", "lead", "analyst", "Inspect sources");
	run("finish", "demo", "lead", "Compared A and B. ![hidden](https://example.org/a)\n# injected");
	const before = state();
	const { stdout } = run("report", "demo");
	assert.match(stdout, /\.work\/reports\/demo\/report.md/);
	const file = join(cwd, ".work/reports/demo/report.md");
	const md = read(file);
	assert.match(md, /lead.*analyst.*Compared A and B/);
	assert.doesNotMatch(md, /!\[hidden\]|\n# injected/);
	assert.match(md, /No verification/);
	assert.deepEqual(state(), before);
	reject("report", "../demo");
	reject("report", "demo", "extra");
	for (const stage of ["discovery", "collect", "compare", "findings"])
		run("pass", "demo", "Completed " + stage);
	assert.match(read(file), /Completed findings/);
	run("back", "demo", "collect", "More sources");
	assert.match(read(file), /active.*research.*collect/);
});

test("verification reports isolate failed attempts, handle missing images and survive retries", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	const file = join(cwd, ".work/reports/demo/report.md");
	const check = (source) => writeFileSync(join(cwd, "package.json"), JSON.stringify({
		scripts: { "check:ci": "node -e " + JSON.stringify(source) },
	}));
	run("start", "demo", "bugfix", "Verify retry");
	for (const step of ["diagnose", "design", "implement"]) run("pass", "demo", step);
	check(`const fs = require('node:fs'), dir = process.env.BROCCOLI_EVIDENCE_DIR;
		fs.writeFileSync(dir + '/01-start.json', JSON.stringify({action:'Open app', expected:'Ready', observed:'First screen'}));
		fs.writeFileSync(dir + '/01-start.png', 'image');
		fs.writeFileSync(dir + '/02-missing.json', '{}');
		console.log('private-output'); process.exit(1)`.replace(/\s+/g, " "));
	reject("verify", "demo", "First attempt");
	const first = read(file);
	assert.match(first, /Blocked/);
	assert.match(first, /First screen/);
	assert.match(first, /unavailable/);
	assert.doesNotMatch(first, /private-output/);
	const image = join(dirname(file), first.match(/!\[.*?\]\(([^)]+\.png)\)/)[1]);
	assert.ok(existsSync(image));
	check("process.exit(0)");
	run("resume", "demo", "Fixed");
	run("verify", "demo", "Retried");
	run("pass", "demo", "Handed off");
	assert.equal(state().status, "done");
	const md = read(file);
	assert.match(md, /Passed/);
	assert.match(md, /No screenshots/);
	assert.equal(md.match(/First screen/g).length, 1);
	assert.match(md, /Handed off/);
	rmSync(image);
	run("report", "demo");
	assert.doesNotMatch(read(file), /!\[/);
});

test("report storage cannot redirect writes through a directory link", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	run("start", "demo", "research", "Sources");
	const outside = scratch(t);
	symlinkSync(outside, join(cwd, ".work/reports"));
	reject("report", "demo");
	for (const stage of ["discovery", "collect", "compare"])
		run("pass", "demo", stage);
	assert.match(reject("pass","demo","findings").stderr,/Unsafe directory/);
	assert.equal(state().stage,"findings");
	rmSync(join(cwd,".work/reports"));
	run("pass","demo","findings");
	assert.equal(state().status, "done");
	assert.deepEqual(readdirSync(outside), []);
});

test("[solo-overhead] Higher risk retains planning", (t) => {
	const { cwd, run, reject, state } = fixture(t);
	const small = ["--mode", "solo", "--size", "small"];
	for (const scope of ["ui", "api", "mcp", "ai"])
		assert.match(run("start", scope, "feature", "Scoped", ...small, "--scope", scope).stdout, /active discovery/);
	assert.match(run("start", "explicit", "bugfix", "Fix", ...small, "--roles", "explorer").stdout, /active diagnose/);
	assert.match(reject("pass", "explicit", "No analysis").stderr, /Missing result from explorer/);
	assert.match(run("start", "study", "research", "Research", ...small).stdout, /active discovery/);
	assert.match(run("start", "demo", "bugfix", "Fix", ...small).stdout, /active implement/);
	writeFileSync(join(cwd, "new.jsx"), "export const View = () => null;");
	assert.match(reject("pass", "demo", "UI now needed").stderr, /Revisit design/);
	run("back", "demo", "design", "Scope grew");
	assert.equal(state().stage, "design");
	assert.match(reject("pass", "demo", "No evidence").stderr, /--ds/);
	uiDocuments(cwd);
	run("pass", "demo", "Layout", "--ds", design);
	assert.equal(state().stage, "implement");
	assert.equal(state().size, undefined);
	const file = join(cwd, ".agents/workflows/feature.yaml");
	writeFileSync(file, read(file).replace("  - design", "  - compare\n  - design"));
	assert.match(run("start", "custom", "feature", "Local step", ...small).stdout, /active discovery/);
});
