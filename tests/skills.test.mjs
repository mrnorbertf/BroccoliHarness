import { design as uiDesign } from "./ui-fixture.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { parse, stringify } from "yaml";
import { updates } from "../.agents/scripts/skill-updates.mjs";
import { checkSkills, skills } from "../.agents/scripts/skills.mjs";

const read = (path) => readFileSync(path, "utf8");
const runner = resolve(".agents/scripts/workflow.mjs");
function run(cwd, ...args) {
	return spawnSync(process.execPath, [runner, ...args], {
		cwd,
		encoding: "utf8",
	});
}
function product(t) {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-skills-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const r = spawnSync(
		process.execPath,
		["scripts/broccoli.mjs", "create", "pilot", "--out", join(dir, "pilot")],
		{ encoding: "utf8" },
	);
	assert.equal(r.status, 0, r.stderr);
	return join(dir, "pilot");
}
test("scoped recommendations survive handoff, retry and mode selection", (t) => {
	const cwd = product(t);
	const start = run(
		cwd,
		"start",
		"task",
		"bugfix",
		"retry",
		"--scope",
		"api",
		"--mode",
		"solo",
	);
	assert.equal(start.status, 0, start.stderr);
	const pass = () => run(cwd, "pass", "task", "evidence");
	pass();
	assert.match(pass().stdout, /broccoli-axum-development/);
	const verify = pass().stdout;
	assert.match(verify, /broccoli-rust-testing/);
	assert.doesNotMatch(verify, /react|playwright/);
	assert.match(run(cwd, "status", "task").stdout, /broccoli-rust-testing/);
	const back = run(cwd, "back", "task", "implement", "changed input");
	assert.match(back.stdout, /broccoli-axum-development/);
	const state = parse(read(join(cwd, ".work/task.yaml")));
	assert.deepEqual(state.scope, ["api"]);
	assert.equal(state.mode, "solo");
	assert.equal(
		run(cwd, "start", "bad", "feature", "x", "--scope", "unknown").status,
		1,
	);
});
test("pipeline validates scopes, selects only applicable stages and deduplicates", () => {
	const selected = run(".", "skills", "verify", "web,ui,e2e");
	assert.equal(selected.status, 0, selected.stderr);
	assert.equal(selected.stdout.match(/broccoli-playwright-expert/g)?.length, 1);
	assert.match(selected.stdout, /broccoli-react-testing/);
	assert.match(selected.stdout, /broccoli-better-accessibility/);
	assert.doesNotMatch(selected.stdout, /axum/);
	assert.equal(run(".", "skills", "invalid", "web").status, 1);
	assert.doesNotMatch(run(".", "skills", "findings", "api").stdout, /SKILL.md/);
	for (const stage of ["discovery", "findings", "deliver"]) {
		const ui = run(".", "skills", stage, "ui");
		assert.match(ui.stdout, /broccoli-tailwind-design-system/);
		assert.match(ui.stdout, /broccoli-better-accessibility/);
	}
});
test("generated AI and MCP workflows select AI guidance once, including after resumption", (t) => {
	const cwd = product(t);
	symlinkSync(resolve("node_modules"), join(cwd, "node_modules"), "dir");
	const generated = (...args) => {
		const result = spawnSync(process.execPath, [".agents/scripts/workflow.mjs", ...args], {
			cwd,
			encoding: "utf8",
		});
		assert.equal(result.status, 0, result.stderr);
		return result.stdout;
	};
	const skill = /\.agents\/skills\/broccoli-ai\/SKILL\.md/g;
	for (const scope of ["ai", "mcp", "ai,mcp"]) {
		const id = scope.replace(",", "-");
		assert.equal(generated("skills", "implement", scope).match(skill)?.length, 1);
		generated("start", id, "bugfix", "Verify AI guidance", "--scope", scope);
		generated("pass", id, "Diagnosis recorded");
		generated("pass", id, "Design recorded");
		const status = generated("status", id);
		assert.match(status, /^stage: implement$/m);
		assert.equal(status.match(skill)?.length, 1);
		assert.deepEqual(parse(read(join(cwd, ".work", id + ".yaml"))).scope, scope.split(","));
		for (const stage of ["deliver", "findings"]) {
			assert.doesNotMatch(generated("skills", stage, scope), skill);
		}
	}
	assert.doesNotMatch(generated("skills", "implement", "backend"), skill);
});
test("product check rejects a broken parent link", (t) => {
	const cwd = product(t);
	const file = join(cwd, ".agents/skills/broccoli-rust-patterns/SKILL.md");
	writeFileSync(
		file,
		read(file).replace(
			"github.com/affaan-m/ECC/",
			"github.com/invalid/invalid/",
		),
	);
	const check = run(cwd, "check");
	assert.equal(check.status, 1);
	assert.match(check.stderr, /broccoli-rust-patterns/);
});

test("a parent cannot silently disappear from update checks", (t) => {
	const cwd = product(t);
	const file = join(cwd, ".agents/skill-sources.yaml");
	const data = parse(read(file));
	delete data.skills["broccoli-rust-patterns"];
	writeFileSync(file, stringify(data));
	const check = run(cwd, "check");
	assert.equal(check.status, 1);
	assert.match(check.stderr, /broccoli-rust-patterns.*skill-sources.yaml/);
});

test("all 23 reviewed snapshots are pinned and routed", () => {
	assert.equal(checkSkills({ originals: true }), 23);
	const names = new Set();
	for (const stage of ["design", "implement", "verify", "collect"]) {
		const r = run(".", "skills", stage, "api,web,ui,async,vite,e2e,creative,landing,visualize,native,search,analogs");
		assert.equal(r.status, 0, r.stderr);
		for (const m of r.stdout.matchAll(/skills\/(broccoli-[a-z-]+)\/SKILL.md/g))
			names.add(m[1]);
	}
	assert.deepEqual(names, new Set(Object.keys(skills)));
	const catalog = read("docs/skills.md");
	const pilot = read("docs/skills-github.md").split("## Sources")[0];
	for (const item of Object.values(skills)) {
		assert.ok(catalog.includes(`[${item.parent}](https://github.com/${item.repo}/blob/${item.commit}/`));
		if (!item.scopes.some((s) => ["creative", "landing", "visualize", "search", "analogs"].includes(s)))
			assert.ok(pilot.includes(`[${item.parent}](`));
	}
});

test("research scopes independently select the matching skills in the harness and product", (t) => {
	const cwd = product(t);
	symlinkSync(resolve("node_modules"), join(cwd, "node_modules"), "dir");
	const rea = ".agents/skills/broccoli-rea/SKILL.md";
	const reach = ".agents/skills/broccoli-agent-reach/SKILL.md";
	for (const dir of [".", cwd]) {
		for (const stage of ["discovery", "collect", "compare"]) {
			for (const [scope, expected] of [
				["search", [reach]],
				["analogs", [rea]],
				["search,analogs,search", [reach, rea]],
			]) {
				const result = run(dir, "skills", stage, scope);
				assert.equal(result.status, 0, result.stderr);
				assert.deepEqual(result.stdout.trim().split("\n").sort(), expected.sort());
			}
		}
		assert.doesNotMatch(run(dir, "skills", "collect", "web").stdout, /broccoli-(rea|agent-reach)/);
	}
	const start = run(cwd, "start", "survey", "research", "Compare options", "--scope", "search,analogs");
	assert.equal(start.status, 0, start.stderr);
	const collect = run(cwd, "pass", "survey", "Compare equivalent public scenarios");
	assert.equal(collect.status, 0, collect.stderr);
	assert.ok(collect.stdout.includes(rea));
	assert.ok(collect.stdout.includes(reach));
	const check = run(cwd, "check");
	assert.equal(check.status, 0, check.stderr);
});

test("a corrupt original fails the offline check without affecting the product", (t) => {
	const cwd = product(t);
	cpSync("vendor/skills", join(cwd, "vendor/skills"), { recursive: true });
	writeFileSync(
		join(cwd, "vendor/skills/broccoli-rust-testing.md.orig"),
		"corrupt",
	);
	const check = spawnSync(
		process.execPath,
		[resolve(".agents/scripts/skills.mjs"), "--originals"],
		{ cwd, encoding: "utf8" },
	);
	assert.equal(check.status, 1);
	assert.match(check.stderr, /broccoli-rust-testing/);
	assert.equal(run(cwd, "check").status, 0);
});

test("upstream comparison isolates directory and license changes, caches API reads and reports missing paths", async () => {
	const pin = "a".repeat(40),
		head = "b".repeat(40),
		folder = "c".repeat(40),
		original = "d".repeat(40);
	const source = { repo: "org/example", commit: pin, tree: original };
	const items = {
		one: { ...source, path: "skills/one" },
		two: { ...source, path: "skills/two" },
		removed: { ...source, path: "skills/deleted" },
	};
	const calls = [];
	let changedLicense = false;
	async function request(path) {
		calls.push(path);
		if (path.endsWith("commits/HEAD")) return { sha: head };
		if (path.endsWith(folder))
			return {
				tree: [
					{ type: "tree", path: "one", sha: original },
					{ type: "tree", path: "two", sha: "e".repeat(40) },
				],
			};
		return {
			tree: [
				{ type: "tree", path: "skills", sha: folder },
				{
					type: "blob",
					path: "LICENSE-CONTENT",
					sha: changedLicense && path.endsWith(head) ? head : pin,
				},
			],
		};
	}
	const before = structuredClone(items);
	const report = await updates(items, request);
	assert.deepEqual(
		report.map((x) => x.status),
		["current", "changed", "missing"],
	);
	assert.equal(calls.length, 4);
	changedLicense = true;
	assert.equal((await updates(items, request))[0].licenseChanged, true);
	assert.equal((await updates(items, request))[0].status, "changed");
	assert.deepEqual(items, before);
});

test("an API error or truncated tree cannot give a clean update report", async () => {
	const items = { pilot: skills["broccoli-axum-development"] };
	for (const request of [
		async () => {
			throw new Error("offline");
		},
		async (path) =>
			path.endsWith("HEAD")
				? { sha: "a".repeat(40) }
				: { truncated: true, tree: [] },
	])
		assert.equal((await updates(items, request))[0].status, "error");
});

test("creative choices stay separate from UI, landing and interactive explanations", (t) => {
	const cwd = product(t);
	const select = (...args) => {
		const r = run(cwd, ...args);
		assert.equal(r.status, 0, r.stderr);
		return r.stdout;
	};
	const creative = select("skills", "design", "creative");
	assert.match(creative, /broccoli-antialgorithm/);
	assert.doesNotMatch(creative, /tailwind|scrolltide|visualize|--ds/);
	for (const scope of ["api", "web"])
		assert.doesNotMatch(select("skills", "design", scope), /antialgorithm|scrolltide|visualize/);
	for (const [scope, skill, other] of [
		["landing", /broccoli-scrolltide/, /broccoli-antialgorithm/],
		["visualize", /broccoli-visualize/, /broccoli-scrolltide/],
	]) {
		select("start", scope, "feature", "demo", "--scope", scope);
		select("pass", scope, "brief");
		assert.match(run(cwd,"pass",scope,"criteria").stderr,/Missing .*proposal.md/);
		cpSync(join(cwd,"changes/project-health"),join(cwd,"changes",scope),{recursive:true});
		select("pass", scope, "criteria");
		const design = select("status", scope);
		assert.match(design, skill);
		assert.doesNotMatch(design, other);
		assert.match(design, /broccoli-tailwind-design-system/);
		assert.match(design, /broccoli-better-accessibility/);
		assert.match(run(cwd, "pass", scope, "no decision").stderr, /--ds/);
		select("pass", scope, "decision", "--ds", uiDesign);
		assert.match(select("pass", scope, "built"), skill);
		assert.match(run(cwd, "verify", scope, "missing evidence").stderr, /--ds/);
	}
	const combined = select("skills", "design", "ui,visualize,landing,creative,ui");
	for (const id of ["antialgorithm", "scrolltide", "visualize", "tailwind-design-system"])
		assert.equal(combined.split("broccoli-" + id + "/SKILL.md").length, 2);
});

test("root skills track the tree, detect removals and reject missing tree metadata", async () => {
	const pin = "a".repeat(40), head = "b".repeat(40), tree = "c".repeat(40);
	const root = { demo: { repo: "org/demo", path: ".", commit: pin, tree } };
	const check = async (sha, present = true) => {
		const [row] = await updates(root, async (path) => {
			if (path.endsWith("/commits/HEAD")) return { sha: head, commit: { tree: { sha } } };
			assert.ok([pin, head].some((id) => path.endsWith("/git/trees/" + id)));
			return { tree: present ? [{ path: "SKILL.md", type: "blob" }] : [] };
		});
		return row;
	};
	assert.equal((await check(tree)).status, "current");
	const changed = await check("d".repeat(40));
	assert.equal(changed.status, "changed");
	assert.equal(changed.tree, "d".repeat(40));
	assert.equal((await check(tree, false)).status, "missing");
	assert.equal((await check(undefined)).status, "error");
});

test("[design-routing] Apply routed skills", async t => {
	const cwd = product(t);
	symlinkSync(resolve("node_modules"), join(cwd, "node_modules"), "dir");
	const cli = (...args) => spawnSync(process.execPath, [".agents/scripts/workflow.mjs", ...args], {cwd, encoding:"utf8"});
	const { buildCard } = await import(join(cwd, ".agents/scripts/cards.mjs"));
	const { validateRecord } = await import(join(cwd, ".agents/scripts/ui-review.mjs"));
	for (const [stage, role, methods] of [
		["requirements","analyst",["ui-ux-pro-max","bencium-ux-designer","visualize"]],
		["design","architect",["frontend-design","ui-ux-pro-max","bencium-ux-designer","visualize","accesslint","web-design-guidelines"]],
		["implement","implementer",["frontend-design","visualize","bencium-ux-designer"]],
		["verify","qa",["web-design-guidelines","accesslint","visualize"]],
	]) {
		const state = { change:"pilot", stage, goal:"Edit a task", scope:["ui"], adaptive:{skills:[]} };
		const handoff = { ...state, status:"active", attempt:1, revision:"base" };
		const card = buildCard({cwd,state,handoff,role});
		for (const method of methods) {
			const path = ".agents/skills/broccoli-" + method + "/SKILL.md";
			assert.equal(card.skills.filter(file=>file===path).length,1);
			assert.ok(card.instructions.includes(read(join(cwd,path))),method);
		}
		assert.doesNotMatch(card.skills.join(" "),/react-native-skills/);
	}
	for (const goal of ["React Native screen","Expo navigation","export API"]) {
		const result = spawnSync(process.execPath,[".agents/scripts/plan.mjs",goal],{cwd,encoding:"utf8"});
		assert.equal(result.status,0,result.stderr);
		const plan = JSON.parse(result.stdout);
		assert.equal(plan.scopes.includes("native"),goal !== "export API");
		if (goal === "export API") assert.doesNotMatch(result.stdout,/broccoli-visualize/);
		else {
			assert.ok(plan.scopes.includes("ui"));
			assert.match(result.stdout,/broccoli-react-native-skills/);
			assert.doesNotMatch(result.stdout,/broccoli-web-design-guidelines/);
		}
	}
	for (const file of ["apps/mobile/src/api.ts", "android/src/Client.kt", "ios/Transport.swift"]) {
		const result = spawnSync(process.execPath,[".agents/scripts/plan.mjs","Update API client","--files",file],{cwd,encoding:"utf8"});
		assert.equal(result.status,0,result.stderr);
		const plan = JSON.parse(result.stdout);
		assert.ok(plan.scopes.includes("api"));
		assert.ok(!plan.scopes.includes("native") && !plan.scopes.includes("ui"),file);
	}
	assert.throws(()=>validateRecord("design",uiDesign,["ui","native"]), /native/);
	const native = JSON.parse(uiDesign);
	Object.assign(native.surfaces[0], {platform:"native", nativePlan:"Test Android back navigation and font scaling"});
	assert.equal(validateRecord("design",JSON.stringify(native),["ui","native"])[0].platform,"native");
	assert.match(cli("skills","verify","native").stdout,/react-native-skills/);
	assert.doesNotMatch(cli("skills","verify","native").stdout,/web-design-guidelines/);
	const id = "routed";
	cpSync(join(cwd,"changes/project-health"),join(cwd,"changes",id),{recursive:true});
	for (const args of [["start",id,"feature","Edit a task","--scope","ui"],["pass",id,"intent"],["pass",id,"criteria"]]) {
		const result = cli(...args);
		assert.equal(result.status,0,result.stderr);
	}
	for (const key of ["direction","rationale","journey","mechanism"]) {
		const data = JSON.parse(uiDesign);
		data.surfaces.push({...data.surfaces[0],id:"second",[key]:"done"});
		assert.match(cli("pass",id,"decision","--ds",JSON.stringify(data)).stderr,new RegExp("second skill evidence: "+key));
	}
	const approved = cli("pass",id,"decision","--ds",uiDesign);
	assert.equal(approved.status,0,approved.stderr);
});
