// Local experiment only. No agent calls, network access or changes to an existing product.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { library, smoke, trials } from "./inputs.mjs";
import { scale } from "./scale.mjs";

const [dest] = process.argv.slice(2);
if (!dest) throw new Error("Pass a new temporary directory");
const root = resolve(dest);
mkdirSync(root);
const harness = fileURLToPath(new URL("../../", import.meta.url));
const node = (cwd, ...args) => execFileSync(process.execPath, args, { cwd, stdio: "pipe",
	env: { ...process.env, CODEX_THREAD_ID: "pilot-seed" } });
node(root, join(harness, "scripts/broccoli.mjs"), "create", "starter");
const starter = join(root, "starter");
const runner = readFileSync(join(harness, "tests/fixtures/title-ci.mjs"), "utf8").replace("Title tests", "Library tests");

for (const [id, { route, title, request, partial }] of Object.entries({ ...trials, ...scale })) {
	for (const phase of ["cold", "resume"]) {
		for (const arm of ["plain", "solo"]) {
			const dir = join(root, [id, phase, arm].join("-"));
			const put = (file, text) => writeFileSync(join(dir, file), text);
			mkdirSync(join(dir, "tests"), { recursive: true });
			execFileSync("git", ["init", "-q", "-b", "main"], { cwd: dir });
			cpSync(join(starter, ".gitignore"), join(dir, ".gitignore"));
			put("library.mjs", library);
			put("tests/smoke.test.mjs", smoke);
			const name = "[" + id + "] " + title;
			put("TASK.md", [
				id + " (" + route + ")", request, "",
				"Work in library.mjs and tests/. Keep existing checks intact. Add meaningful Node tests.",
				"Include a passing test titled " + JSON.stringify(name) + ". Run node --test tests/*.test.mjs.",
				"Rows have numeric ids and string owner, title and url fields. The read flag is optional.",
				phase === "resume" ? "Interrupted at implementation. Keep the red test in tests/started.test.mjs and finish the task." : "",
			].join("\n"));
			if (phase === "resume") put("tests/started.test.mjs", smoke.split("\ntest(")[0] +
				"\ntest(" + JSON.stringify(name) + ", () => {\n  " + partial + "\n});\n");
			if (arm === "plain") continue;

			for (const file of [".agents", ".codex", "AGENTS.md", "docs", "broccoli.yaml", ".broccoli"])
				cpSync(join(starter, file), join(dir, file), { recursive: true });
			for (const dep of ["yaml", "smol-toml"])
				cpSync(join(harness, "node_modules", dep), join(dir, "node_modules", dep), { recursive: true, dereference: true });
			put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
			put("package.json", JSON.stringify({ name: "library", private: true, scripts: {
				workflow: "node .agents/scripts/workflow.mjs", roadmap: "node .agents/scripts/roadmap.mjs",
				"check:ci": "node library-ci.mjs",
			} }));
			put("library-ci.mjs", runner);
			put("ROADMAP.md", readFileSync(join(starter, "ROADMAP.md"), "utf8")
				.replace(/^- `first-scenario`.*$/m, "- `" + id + "` " + request));
			const change = "changes/" + id;
			mkdirSync(join(dir, change), { recursive: true });
			put(change + "/proposal.md", [
				"## Goal", title, "", "## Why", request, "",
				"## Approach", "Update the library while preserving existing checks.", "",
				"### Scenario: " + title, request, "",
			].join("\n"));
			put(change + "/design.md", "# Library\n\n[Proposal](proposal.md)\n\nImplement the operation in library.mjs and test its public result.\n");
			if (phase === "resume") {
				const step = (action, ...args) => node(dir, ".agents/scripts/workflow.mjs", action, id, ...args);
				step("start", route, request, "--mode", "solo");
				for (let i = 0; i < (route === "bugfix" ? 2 : 3); i++) step("pass", "See TASK.md and the red test");
				step("block", "Interrupted at implementation after adding the red test");
			}
		}
	}
}
