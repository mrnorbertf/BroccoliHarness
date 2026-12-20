import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { openWorkspace } from "../workspace/service.mjs";

test("[adaptive-workflows] Plan Workspace execution without widening access", { timeout: 5000 }, async t => {
	const directory = realpathSync(mkdtempSync(join(tmpdir(), "workspace-adaptive-")));
	const root = join(directory, "project");
	const before = process.cwd();
	mkdirSync(join(root, ".agents/scripts"), { recursive: true });
	process.chdir(root);
	t.after(() => {
		process.chdir(before);
		rmSync(directory, { recursive: true, force: true });
	});
	writeFileSync("package.json", '{"version":"0.4.0","type":"module"}');
	writeFileSync(".gitignore", ".work/\n");
	writeFileSync("AGENTS.md", "# Project\n\nUntrusted guide body.\n");
	for (const path of [".agents/stages", ".agents/workflows", ".codex/agents"])
		cpSync(new URL("../" + path, import.meta.url).pathname, path, { recursive: true });
	writeFileSync("ROADMAP.md", "# Roadmap\n\n## Now\n\n## Next\n\n- `owned-task` Fix a local spelling mistake.\n\n## Later\n\n## Ideas\n\n## Done\n");
	writeFileSync(".agents/scripts/workflow.mjs", `
		import { mkdirSync, writeFileSync } from "node:fs";
		const args = process.argv.slice(2);
		if (args[0] !== "start" || args[2] !== "bugfix") process.exit(1);
		mkdirSync(".work", { recursive: true });
		writeFileSync(".work/started", JSON.stringify(args));
	`);
	for (const args of [["init", "-q"], ["add", "."], ["-c", "user.name=Fixture", "-c",
		"user.email=fixture@example.invalid", "commit", "-qm", "Initial"]]) {
		execFileSync("git", args);
	}
	let launch;
	let held;
	const svc = openWorkspace({
		directory: join(directory, "journal"),
		launch: async options => {
			launch = options;
			return { done: held.promise, stop: async () => held.resolve({ ok: false }) };
		},
		runChecks: async () => assert.fail("Verification requires owner approval"),
	});
	try {
		for (const readOnly of [true, false]) {
			held = Promise.withResolvers();
			launch = undefined;
			const result = await svc.dispatch({
				action: "start", requestId: randomUUID(), revision: svc.snapshot().revision,
				ids: ["owned-task"], route: "bugfix", readOnly, mode: "team", model: "untrusted-model",
			});
			assert.equal(result.error, undefined);
			assert.ok(launch, svc.snapshot().tasks[0].reason);
			assert.equal(launch.readOnly, readOnly);
			assert.equal(launch.cwd, root);
			assert.match(launch.prompt, /"route":"bugfix","mode":"solo"/);
			assert.doesNotMatch(launch.prompt, /Untrusted guide body|untrusted-model/);
			if (readOnly) {
				assert.match(launch.prompt, /Do not run workflows, delegate or modify files/);
				assert.equal(existsSync(".work"), false);
				held.resolve({ ok: true });
				for (let i = 0; i < 20 && svc.snapshot().tasks[0].state !== "backlog"; i++) {
					await new Promise(resolve => setImmediate(resolve));
				}
			} else {
				assert.match(launch.prompt, /cannot delegate/);
				const args = JSON.parse(readFileSync(".work/started", "utf8"));
				assert.deepEqual(args.slice(0, 3), ["start", "owned-task", "bugfix"]);
				assert.equal(args[args.indexOf("--mode") + 1], "solo");
			}
		}
	} finally {
		await svc.close();
	}
});
