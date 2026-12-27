import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { approveDocuments, evidenceGraph, validateChange } from "../.agents/scripts/artifacts.mjs";

const cli = resolve(".agents/scripts/artifacts.mjs");
function fixture(t) {
	const home = process.cwd();
	const cwd = mkdtempSync(join(tmpdir(),"linked-"));
	process.chdir(cwd);
	t.after(()=>{process.chdir(home);rmSync(cwd,{recursive:true,force:true});});
	const run = (...args) => spawnSync(process.execPath,[cli,...args],{cwd,encoding:"utf8"});
	assert.equal(run("init","home","--ui").status,0);
	assert.equal(run("init","home").status,1);
	assert.equal(run("validate").status,1);
	const put = (name,body)=>writeFileSync("changes/home/"+name+".md",body);
	put("proposal","## Goal\nHome\n## Why\nContinuity\n## Approach\nNew route\n### Scenario: Keyboard\nUse Tab.");
	put("design","[Proposal](proposal.md)\nUse the router.");
	put("ux","[Proposal](proposal.md) [Design](design.md)\nKeep focus visible.");
	const state = {change:"home",stage:"requirements",route:"feature",scope:["ui"]};
	return {cwd,state,put,run};
}

test("[linked-artifacts] Connect the visual plan",t=>{
	const {cwd,state,run} = fixture(t);
	assert.equal(run("validate").status,0);
	approveDocuments(cwd,state);
	state.stage="design";
	const graph = approveDocuments(cwd,state);
	assert.equal(graph.version,"0.8.25");
	const json = path=>JSON.parse(readFileSync(path,"utf8"));
	const data = json(graph.path);
	const edges = data.links ?? data.edges;
	assert.deepEqual(edges.filter(e=>e.source==="ux").map(e=>e.target).sort(),["design","proposal"]);
	const result = evidenceGraph(cwd,state,{scenarios:[{name:"Keyboard",test:"[home] Keyboard",status:"passed"}]},"abc123");
	const final = json(result.path);
	const targets = (final.links ?? final.edges).filter(e=>e.source==="evidence_0").map(e=>e.target);
	assert.ok(targets.includes("revision"));
	assert.ok(targets.includes(final.nodes.find(n=>n.label==="Keyboard").id));
});

test("[linked-artifacts] Reject broken traceability",t=>{
	const {cwd,state,put} = fixture(t);
	approveDocuments(cwd,state);
	state.stage="design";
	put("ux","[Proposal](proposal.md)\n<!-- [Design](design.md) -->\nFocus.");
	assert.throws(()=>approveDocuments(cwd,state),/design.md/);
	put("ux","[Proposal](proposal.md) [Design](design.md)\nFocus.");
	approveDocuments(cwd,state);
	state.stage="implement";
	put("design","[Proposal](proposal.md)\nA different route.");
	assert.throws(()=>approveDocuments(cwd,state),/Changed design/);
	put("design","[Proposal](proposal.md) [Ghost](missing.md)\nInvalid.");
	assert.throws(()=>validateChange(cwd,"home"),/Broken link/);
	put("design","[Proposal](proposal.md)\nValid.");
	const missing = spawnSync(process.execPath,[cli,"graph","home"],{
		cwd,encoding:"utf8",env:{...process.env,GRAPHIFY_PYTHON:join(cwd,"not-installed")}});
	assert.equal(missing.status,1);
	assert.match(missing.stderr,/Graphify failed/);
	rmSync("changes/home/ux.md");
	assert.throws(()=>approveDocuments(cwd,state),/Missing .*ux.md/);
	symlinkSync("design.md","changes/home/ux.md");
	assert.throws(()=>validateChange(cwd,"home"),/Unsafe/);
});
