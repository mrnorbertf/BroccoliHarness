import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { existsSync, readFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { report } from "../../scripts/mode-evals.mjs";

export const reset = { criterion: "Reset clears the counter", check: "Reset", source: "counter.test", observation: null };

export function runRecovery(t, {
	file = "counter.js", goal = "Fix counter reset", scope = "web", rows = [reset],
	planningModel, updates = [{ ...reset, observation: "Observed zero" }], model, kind, teamPrecheck = false, mode = "team",
}) {
	const dir = mkdtempSync(join(tmpdir(), "simulated-mode-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const fixture = `
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
function check(root) {
	const ok = readFileSync(join(root, ${JSON.stringify(file)}), "utf8") === "fixed";
	return { ok, status: +!ok, passed: +ok, failed: +!ok, summary: ok ? "passed" : "failed reset" };
}
export function prepare(task, root) {
	writeFileSync(join(root, ${JSON.stringify(file)}), "broken");
	return { files: [${JSON.stringify(file)}], goal: ${JSON.stringify(goal)}, scope: ${JSON.stringify(scope)}, brief: "Reset clears the counter", check };
}
if (import.meta.main) console.log(JSON.stringify(check(process.argv[4])));
`;
	const grader = createHash("sha256").update(JSON.stringify(fixture)).digest("hex");
	writeFileSync(join(dir, "grader.mjs"), fixture);
	writeFileSync(join(dir, "criteria.json"), JSON.stringify({ grader, tasks: { counter: { passed: 1, rows } } }));
	writeFileSync(join(dir, "probe.mjs"), `
import { appendFileSync } from "node:fs";
export function probe() {
	appendFileSync(new URL("./calls", import.meta.url), "x");
	return ${JSON.stringify(updates)};
}`);
	writeFileSync(join(dir, "model"), `#!/usr/bin/env node
const fs = require("node:fs");
const prompt = fs.readFileSync(0, "utf8");
const candidate = ${JSON.stringify(file)};
${model}
console.log(JSON.stringify({ type: "item.completed", item: { type: "agent_message", text: note } }));
console.log(JSON.stringify({ type: "turn.completed", usage: { input_tokens: 3, cached_input_tokens: 1, output_tokens: 1 } }));
`, { mode: 0o755 });
	const row = JSON.parse(execFileSync(process.execPath, ["scripts/mode-evals.mjs", join(dir, "grader.mjs"), "counter", mode,
		...(planningModel ? ["--planning-model", planningModel] : []),
		...(teamPrecheck ? ["--team-precheck"] : []),
		"--recover", "--criteria", join(dir, "criteria.json"), "--probe", join(dir, "probe.mjs")], {
		env: { ...process.env, NODE_TEST_CONTEXT: undefined, CODEX_APP_RUNTIME_CLI_PATH: join(dir, "model"), KIND: kind },
	}));
	if (teamPrecheck) {
		const calls = join(dir, "calls");
		assert.equal(existsSync(calls) ? readFileSync(calls, "utf8") : "", row.precheckRevision || row.recovery ? "x" : "");
	}
	return row;
}

export function withControls(row, criteria = row.criteria) {
	const controls = ["solo", "auto"].map(mode => {
		const { recovery, ...control } = row;
		return { ...control, criteria, mode, status: "failed", sessions: [] };
	});
	return report([...controls, row]);
}
