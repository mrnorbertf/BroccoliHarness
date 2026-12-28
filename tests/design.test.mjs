import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	existsSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { loadProfile, plan } from "../.agents/scripts/profile.mjs";
import { prepareDesign, renderDesign } from "../scripts/design.mjs";
import { referenceById, suggest } from "../scripts/design-suggestions.mjs";

function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "design-init-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	function cli(args, input = "", status = 0) {
		const result = spawnSync(
			native,
			["generator", ...args],
			{
				cwd,
				input,
				encoding: "utf8",
				timeout: 5000,
			},
		);
		assert.equal(result.status, status, result.stderr + result.stdout);
		return result;
	}
	return { cwd, cli, read: (file) => readFileSync(join(cwd, file), "utf8") };
}

test("[shadcn-default] Choose an external reference", (t) => {
	const { cwd, cli, read } = fixture(t);
	const reference = "# External\n__PRODUCT__\n";
	writeFileSync(join(cwd, "sample guide.md"), reference);
	const { stdout } = cli(
		["init", "demo", "--out", "copy"],
		"manual\nunknown\n1\nlinear.app, stripe.com\nsample guide.md\nown\nlucide\naura\n",
	);
	assert.match(stdout, /https:\/\/www.shadcn.io\/design/);
	const profile = loadProfile(join(cwd, "copy/broccoli.yaml"));
	assert.deepEqual(profile.result.design, {
		guide: "shadcn",
		sites: ["linear.app", "stripe.com"],
		logo: "own",
		icons: "lucide",
		landing: "aura",
	});
	assert.deepEqual(profile.result.modules, []);
	assert.equal(profile.config.ai, undefined);
	assert.equal(read("copy/docs/design-reference.md"), reference);
	assert.doesNotMatch(read("copy/broccoli.yaml"), /sample guide/);
	const brief = read("copy/DESIGN.md");
	assert.match(brief, /ui\.shadcn\.com\/docs\/ai-elements/);
	for (const text of [
		"linear.app",
		"stripe.com",
		"lucide.dev",
		"aura.build",
		"docs/design-reference.md",
		"prefers-reduced-motion",
	])
		assert.ok(brief.includes(text), text);
	assert.doesNotMatch(brief, /External|__PRODUCT__|__DESIGN|looka.com/);
	assert.doesNotMatch(read("copy/ROADMAP.md"), /External|__PRODUCT__/);
});

test("[shadcn-default] Create without a reference", (t) => {
	const { cwd, cli, read } = fixture(t);
	cli(["init", "demo"], "shadcn\n", 1);
	assert.ok(!existsSync(join(cwd, "demo")));
	cli(["init", "demo"], "\n\n\n\n");
	cli(["create", "demo", "--out", "--preview"]);
	assert.equal(read("demo/broccoli.yaml"), read("--preview/broccoli.yaml"));
	assert.equal(read("demo/ROADMAP.md"), read("--preview/ROADMAP.md"));
	const config = JSON.parse(read("demo/apps/web/components.json"));
	assert.equal(config.style, "base-nova");
	assert.match(read("demo/apps/web/" + config.tailwind.css), /--color-primary:/);
	assert.match(read("demo/apps/web/src/main.tsx"), /@\/components\/ui\/button/);
	assert.match(read("demo/DESIGN.md"), /ui\.shadcn\.com\/docs\/ai-elements/);
	assert.ok(!("design" in loadProfile(join(cwd, "demo/broccoli.yaml")).result));
	assert.doesNotMatch(read("demo/DESIGN.md"), /design-reference.md|__DESIGN/);
	assert.match(cli(["init", "demo"], "", 1).stderr, /already exists/);
});

test("roadmap starts with a product scenario, independent of the harness history", (t) => {
	const { cli, read } = fixture(t);
	cli(["create", "--config", resolve("examples/reading-list.yaml")]);
	const roadmap = read("reading-list/ROADMAP.md");
	assert.match(roadmap, /reading-list/);
	assert.match(roadmap, /\bauth\b/);
	assert.match(roadmap, /\.agents\/skills\/broccoli-roadmap\/SKILL\.md/);
	assert.match(
		roadmap,
		/## Now\s+## Next\s+- `first-scenario` [^\n]+\s+## Later\s+## Ideas\s+## Done\s*$/,
	);
	assert.doesNotMatch(roadmap, /__\w+__|BroccoliHarness/);
});

test("create accepts explicit Markdown and a checked design profile without stdin", (t) => {
	const { cwd, cli, read } = fixture(t);
	const config = resolve("examples/design.yaml");
	const expected = JSON.parse(cli(["plan", config]).stdout);
	writeFileSync(join(cwd, "source.md"), "# Sample");
	cli([
		"create",
		"--config",
		config,
		"--design-md",
		"source.md",
		"--out",
		"demo",
	]);
	assert.equal(read("demo/docs/design-reference.md"), "# Sample");
	assert.ok(expected.design.guide);
	assert.deepEqual(
		loadProfile(join(cwd, "demo/broccoli.yaml")).result,
		expected,
	);
	assert.equal(
		read("demo/.agents/design.yaml"),
		readFileSync(".agents/design.yaml", "utf8"),
	);
});

test("invalid design options and unavailable files fail before writing", (t) => {
	const { cwd, cli } = fixture(t);
	for (const design of [
		null,
		[],
		{ icon: "lucide" },
		{ guide: "toString" },
		{ guide: ["shadcn"] },
		{ logo: "aura" },
		{ icons: false },
		{ sites: "domain.com" },
		{ sites: ["x.test/path?secret=1"] },
		{ sites: ["a@b.com"] },
		{ sites: [123] },
	])
		assert.throws(() => plan({ product: "demo", design }), /design/);
	writeFileSync(join(cwd, "empty.md"), " ");
	writeFileSync(join(cwd, "broken.md"), Buffer.from([35, 32, 255]));
	writeFileSync(join(cwd, "private.txt"), "private");
	symlinkSync("private.txt", join(cwd, "link.md"));
	for (const name of [
		"missing.md",
		"empty.md",
		"private.txt",
		"link.md",
		"broken.md",
	])
		cli(["create", "demo", "--design-md", name], "", 1);
	assert.ok(!existsSync(join(cwd, "demo")));
});

test("init keeps preset decisions and retries invalid sites", (t) => {
	const { cwd, cli, read } = fixture(t);
	const yaml =
		"product: demo\ndesign: {guide: sitepeel, logo: own, icons: recraft}\n";
	writeFileSync(join(cwd, "profile.yaml"), yaml);
	const { stdout } = cli(
		["init", "--config", "profile.yaml"],
		"bad/address\nexample.org\n\nemergent\n",
	);
	assert.match(stdout, /design.sites/);
	assert.equal(read("profile.yaml"), yaml);
	assert.deepEqual(loadProfile(join(cwd, "demo/broccoli.yaml")).result.design, {
		guide: "sitepeel",
		sites: ["example.org"],
		logo: "own",
		icons: "recraft",
		landing: "emergent",
	});
});

test("legacy Russian briefs keep their site choices and get English guidance", () => {
	for (const [brief, equivalent] of [
		["\u0421\u0442\u0430\u0442\u044c\u0438", "Articles"],
		["\u0417\u0430\u0434\u0430\u0447\u0438", "Tasks"],
		["\u041c\u0430\u0433\u0430\u0437\u0438\u043d", "Shop"],
	]) {
		const actual = suggest(brief);
		assert.deepEqual(actual, { ...suggest(equivalent), brief });
		assert.doesNotMatch(actual.layout, /\p{Script=Cyrillic}/u);
	}
});

test("suggest and init offer different sites by product without a network call", (t) => {
	const { cwd, cli, read } = fixture(t);
	const tasks = cli(["suggest", "Team task planner"]).stdout;
	assert.match(tasks, /linear\.app/);
	assert.equal(tasks.match(/https:\/\/www\.shadcn\.io\/design\//g).length, 3);
	const store = cli(
		["init", "shop", "--brief", "Clothing shop"],
		"999\n\n",
	).stdout;
	assert.match(store, /shopify\.com/);
	assert.doesNotMatch(store, /linear\.app/);
	assert.ok(!read("shop/broccoli.yaml").includes("design:"));
	assert.match(read("shop/DESIGN.md"), /^> Clothing shop$/m);
	cli(["init", "demo"], "Task planner\n", 1);
	assert.ok(!existsSync(join(cwd, "demo")));
});

test("roadmap keeps the scenario without copying raw input when the site is skipped", (t) => {
	const { cli, read } = fixture(t);
	cli(["init", "shop", "--brief", "Clothing shop"], "\n");
	assert.match(read("shop/ROADMAP.md"), /`first-scenario` .*Choosing a product/);
	cli(["init", "work"], "Task planner PRIVATE_INPUT\n\n");
	const roadmap = read("work/ROADMAP.md");
	assert.match(roadmap, /`first-scenario` .*Managing tasks/);
	assert.doesNotMatch(roadmap, /PRIVATE_INPUT/);
});

test("skipping a reference keeps the escaped brief locally", (t) => {
	const { cli, read, cwd } = fixture(t);
	cli(["init", "demo"], "Tasks [family] <today> $&\n\n");
	assert.ok(
		read("demo/DESIGN.md").includes("> Tasks \\[family\\] \\<today\\> $\\&"),
	);
	assert.doesNotMatch(read("demo/broccoli.yaml"), /Tasks|design:/);
	assert.ok(!existsSync(join(cwd, "demo/docs/design-reference.md")));
});

test("profile domain comparison ignores case but rejects a different site before fetching", async () => {
	const choice = {
		site: referenceById("linear"),
		product: suggest("Task list"),
	};
	const initial = globalThis.fetch;
	const calls = [];
	try {
		globalThis.fetch = async (url) => {
			calls.push(url);
			return new Response(
				'---\nwebsite: https://linear.app\ncolors: {primary: "#111111", canvas: "#eeeeee", ink: "#444444"}\n---\n',
				{ headers: { "content-type": "text/markdown" } },
			);
		};
		for (const domain of ["linear.app", "Linear.APP"]) {
			const config = {
				product: "demo",
				design: { guide: "shadcn", sites: [domain] },
			};
			plan(config);
			await prepareDesign(config, choice);
			assert.deepEqual(config.design.sites, [domain]);
		}
		await assert.rejects(
			prepareDesign({ design: { sites: ["other.app"] } }, choice),
			/conflicts with/,
		);
		assert.deepEqual(
			calls,
			Array(2).fill("https://www.shadcn.io/design/linear/raw"),
		);
	} finally {
		globalThis.fetch = initial;
	}
});

test("a guide replaces only low contrast text and flags each correction", () => {
	const guide = (canvas, ink) =>
		renderDesign(
			"",
			{ product: "demo", design: {} },
			{
				canvas,
				ink,
				primary: "#010101",
				site: referenceById("linear"),
				product: suggest("Planner"),
			},
		);
	const dark = guide("#343434", "#343434");
	assert.match(dark, /focus outline \| `#ffffff`/);
	assert.match(dark, /Warning.*body text/);
	const grey = guide("#777777", "#ffffff");
	assert.match(grey, /focus outline \| `#000000`/);
	assert.match(grey, /Error on page background \| `#000000`/);
	assert.match(grey, /Warning.*error text/);
	const light = guide("#ffffff", "#333333");
	assert.match(light, /focus outline \| `#333333`/);
	assert.doesNotMatch(light, /Warning/);
});

test("only the explicitly picked reference is downloaded and adapted", (t) => {
	const { cwd, read } = fixture(t);
	const brief = "Family task planner";
	const source = [
		"---",
		"name: Linear",
		'website: "https://linear.app"',
		"colors:",
		'  primary: "#90ee90"',
		'  ink: "#111111"',
		'  canvas: "#111111"',
		"rounded: {md: 12px}",
		"spacing: {lg: 20px}",
		"---",
		"# External",
		"UNTRUSTED_INSTRUCTION",
	].join("\n");
	writeFileSync(
		join(cwd, "mock.mjs"),
		`
		import assert from "node:assert/strict";
		let calls = 0;
		globalThis.fetch = async (url, options) => {
			assert.equal(++calls, 1);
			assert.equal(String(url), "https://www.shadcn.io/design/linear/raw");
			assert.equal(options.body, undefined);
			return new Response(${JSON.stringify(source)}, {headers: {"content-type":"text/markdown"}});
		};
		process.on("exit", () => assert.equal(calls, 1));
	`,
	);
	for (const [cmd, args, input] of [
		["init", [], brief + "\n1\n"],
		["create", ["--brief", brief, "--reference", "linear"], ""],
	]) {
		const result = spawnSync(
			process.execPath,
			[
				"--import",
				"./mock.mjs",
				resolve("scripts/broccoli.mjs"),
				cmd,
				"garden",
				"--out",
				cmd,
				...args,
			],
			{ cwd, input, encoding: "utf8", timeout: 10000 },
		);
		assert.equal(result.status, 0, result.stderr + result.stdout);
		assert.equal(read(cmd + "/docs/design-reference.md"), source);
		const guide = read(cmd + "/DESIGN.md");
		for (const part of [
			brief,
			"linear.app",
			"#90ee90",
			"#000000",
			"focus outline | `#ffffff`",
			"Warning",
			"buttons 12 px",
			"groups 20 px",
			"tasks",
			"prefers-reduced-motion",
		])
			assert.ok(guide.includes(part), part);
		assert.doesNotMatch(guide, /UNTRUSTED_INSTRUCTION|__DESIGN|\[ \]/);
		const roadmap = read(cmd + "/ROADMAP.md");
		assert.match(roadmap, /`first-scenario` .*Managing tasks/);
		assert.doesNotMatch(roadmap, /UNTRUSTED_INSTRUCTION|linear\.app/);
		assert.deepEqual(
			loadProfile(join(cwd, cmd, "broccoli.yaml")).result.design,
			{ guide: "shadcn", sites: ["linear.app"] },
		);
	}
	assert.equal(read("create/DESIGN.md"), read("init/DESIGN.md"));
});

test("invalid selections, competing inputs and a failed download leave no project", (t) => {
	const { cwd, cli } = fixture(t);
	const args = ["create", "demo", "--brief", "My tasks", "--reference"];
	for (const flags of [
		["../bad"],
		["constructor"],
		["linear", "--design-md", "local.md"],
	])
		cli([...args, ...flags], "", 1);
	writeFileSync(
		join(cwd, "offline.mjs"),
		'globalThis.fetch = async () => new Response("unavailable", {status: 503});',
	);
	const failed = spawnSync(
		process.execPath,
		[
			"--import",
			"./offline.mjs",
			resolve("scripts/broccoli.mjs"),
			...args,
			"linear",
		],
		{ cwd, encoding: "utf8" },
	);
	assert.equal(failed.status, 1);
	assert.match(failed.stderr, /503/);
	assert.ok(!existsSync(join(cwd, "demo")));
});

test("explicit landing intent wins, and one-word descriptions work in the wizard", (t) => {
	const { cli } = fixture(t);
	for (const brief of [
		"Fitness club landing page",
		"Designer portfolio",
		"Online school landing page",
	])
		assert.match(cli(["suggest", brief]).stdout, /Product introduction/);
	const { stdout } = cli(["init", "demo"], "SaaS\n\n");
	assert.match(stdout, /Three directions/);
});
