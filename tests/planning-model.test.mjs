import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

test("[diagnosis-design-cost] Planning model affects only diagnosis and design", t => {
	const dir = mkdtempSync(join(tmpdir(), "planning-model-"));
	t.after(() => rmSync(dir, { recursive: true, force: true }));
	const cwd = join(dir, "product");
	execFileSync(process.execPath, [resolve("scripts/broccoli.mjs"), "create", "product"], { cwd: dir });
	mkdirSync(join(cwd, "node_modules"));
	for (const dependency of ["yaml", "smol-toml"])
		symlinkSync(resolve("node_modules", dependency), join(cwd, "node_modules", dependency), "dir");

	const sol = "gpt-6.2-sol";
	const astra = "gpt-6.3-astra";
	const goal = "Fix repeated export ordering";
	const available = ["--models", [astra, sol].join(",")];
	const model = ["--model", astra, "--effort", "low"];
	const scoped = ["--planning-model", sol];
	const run = (script, args, status = 0) => {
		const result = spawnSync(process.execPath, [`.agents/scripts/${script}.mjs`, ...args], { cwd, encoding: "utf8" });
		assert.equal(result.status, status, result.stdout + result.stderr);
		return result.stdout || result.stderr;
	};
	const preview = (...args) => JSON.parse(run("plan", [goal, ...args]));
	const workflow = (...args) => run("workflow", args);
	const handoff = (id = "scoped") => JSON.parse(workflow("handoff", id));

	const defaults = preview("--mode", "team", ...model, ...available);
	const team = preview("--mode", "team", ...model, ...available, ...scoped);
	const { planningModel, agents, ...rest } = team;
	assert.deepEqual(planningModel, { diagnose: sol, design: sol });
	assert.deepEqual(rest, Object.fromEntries(Object.entries(defaults).filter(([key]) => key !== "agents")));
	assert.deepEqual(agents, defaults.agents.map(agent =>
		agent.role !== "lead" && planningModel[agent.stage] ? { ...agent, model: sol } : agent));
	assert.ok(agents.some(agent => agent.role === "architect" && agent.model === sol));
	assert.ok(agents.some(agent => agent.stage === "implement" && agent.model === astra));
	workflow("start", "team", "adaptive", goal, "--mode", "team", "--worktree", "off", ...model, ...available, ...scoped);
	assert.deepEqual(handoff("team").agents, agents);
	assert.equal(handoff("team").planningModel, sol);
	assert.match(run("workflow", ["pass", "team", "No owner result"], 1), /subagent implementer/);

	const feature = preview("--route", "feature", ...model, ...available, ...scoped);
	assert.deepEqual(feature.planningModel, { design: sol });
	assert.equal(preview("--mode", "solo", "--size", "small", ...scoped).planningModel, undefined);
	assert.equal(preview("--route", "research", ...scoped).planningModel, undefined);
	const unavailable = ["--models", astra, ...scoped];
	assert.deepEqual(preview(...model, ...unavailable).blockers, ["Requested planning model unavailable."]);
	assert.match(run("workflow", ["start", "unavailable", "adaptive", goal, ...model, ...unavailable], 1),
		/Requested planning model unavailable/);
	assert.equal(existsSync(join(cwd, ".work/unavailable.yaml")), false);

	const solo = preview("--mode", "solo", ...model, ...available, ...scoped);
	workflow("start", "scoped", "adaptive", goal, "--mode", "solo", "--worktree", "off", ...model, ...available, ...scoped);
	assert.deepEqual(handoff().agents, solo.agents);
	assert.equal(handoff().planningModel, sol);
	assert.ok(solo.agents.every(agent => agent.model === astra));
	workflow("pass", "scoped", "Expected stable order; actual reversed. tests/export.mjs reproduces.");
	assert.equal(handoff().stage, "design");
	assert.equal(handoff().planningModel, sol);
	assert.match(handoff().last, /tests\/export\.mjs/);
	workflow("replan", "scoped", "Review the same constraints");
	assert.equal(handoff().planningModel, sol);
	workflow("replan", "scoped", "Use available Astra for design", "--planning-model", astra);
	assert.equal(handoff().planningModel, astra);
	workflow("pass", "scoped", "Preserve order with the existing sort keys.");
	assert.equal(handoff().stage, "implement");
	assert.equal(handoff().planningModel, undefined);
	assert.deepEqual(handoff().agents, solo.agents);
});
