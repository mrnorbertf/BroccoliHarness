import { native } from "./native.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { plan } from "../.agents/scripts/plan.mjs";
import { parse, stringify } from "yaml";

function fixture(t, ...options) {
	const cwd = mkdtempSync(join(tmpdir(), "planner-"));
	t.after(() => rmSync(cwd, { recursive: true, force: true }));
	for (const dir of [".agents", ".codex/agents", "ROADMAP.md"]) cpSync(dir, join(cwd, dir), { recursive: true });
	symlinkSync(resolve("node_modules"), join(cwd, "node_modules"), "dir");
	const run = (action, ...args) => execFileSync(native,
		["workflow", action, "demo", ...args], { cwd, encoding: "utf8" });
	run("start", "adaptive", "Fix concurrent writes", "--worktree", "off", ...options);
	const checkpoint = join(cwd, ".work/demo.yaml");
	return { run, checkpoint, state: () => parse(readFileSync(checkpoint, "utf8")) };
}

test("[adaptive-execution] Adaptive start records the planner recommendation before applying overrides", t => {
	assert.throws(() => plan({ goal: "Fix concurrent writes", mode: "solo", source: "agent" }), /--reason/);
	const { run, state } = fixture(t, "--source", "agent", "--mode", "solo", "--size", "small", "--route", "improvement",
		"--reason", "Owner requested a local refactor");
	const { adaptive, stage, roles } = state();
	assert.equal(adaptive.recommendation.mode, "team");
	assert.equal(adaptive.recommendation.size, "large");
	assert.equal(adaptive.recommendation.route, "bugfix");
	assert.match(adaptive.recommendation.reasons.join(" "), /concurrency/);
	assert.deepEqual(adaptive.effective, { mode: "solo", size: "small", route: "improvement" });
	assert.equal(adaptive.deviations.length, 3);
	assert.match(run("status"), /Owner requested a local refactor/);
	assert.ok(roles.includes("reviewer"));
	assert.notEqual(stage, "implement");
	run("replan", "Review scope");
	assert.deepEqual(JSON.parse(run("handoff")).recommendation, adaptive.recommendation);
});

test("[adaptive-execution] Legacy workflow records load without a planner recommendation", t => {
	const { run, checkpoint, state } = fixture(t, "--max-agents", "1");
	const original = state();
	assert.equal(original.adaptive.recommendation.mode, "solo");
	assert.deepEqual(original.adaptive.deviations, []);
	for (const field of ["effective", "recommendation", "deviations"]) delete original.adaptive[field];
	original.adaptive.inputs = { mode: "solo" };
	writeFileSync(checkpoint, stringify(original));
	run("replan", "Legacy scope");
	assert.equal(state().mode, "solo");
	assert.equal(JSON.parse(run("handoff")).recommendation, undefined);
});
