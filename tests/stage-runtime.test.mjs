import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync, appendFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { runtime, selectStrategy } from "../.agents/scripts/stage-runtime.mjs";
import { loadTask } from "../.agents/scripts/tasks.mjs";

function fixture(t) {
	const home = process.cwd();
	const base = mkdtempSync(join(tmpdir(),"broccoli-cards-"));
	t.after(()=>{ process.chdir(home); rmSync(base,{recursive:true,force:true}); });
	execFileSync(process.execPath,[resolve("scripts/broccoli.mjs"),"create","pilot"],{cwd:base});
	process.chdir(join(base,"pilot"));
	for (const args of [["init","-b","main"],["add","."],["-c","user.name=Test","-c","user.email=test@example.com","commit","-m","fixture"]])
		execFileSync("git",args,{stdio:"pipe"});
}
const ready = {status:"ready",summary:"Reviewed goal",artifacts:[],evidence:["fixture"]};
test("[stage-runtime] Reconstruct the next stage",async t=>{
	fixture(t);
	const seen=[];
	await runtime(["run","homepage","Build the homepage","--strategy","double","--probes","2"],async ({packet,cwd,write})=>{
		seen.push(packet.stage);
		assert.equal(write,packet.stage==="discovery");
		if (!packet.probe) assert.equal(packet.sandbox,write?"workspace-write":"read-only");
		if (packet.stage==="discovery") {
			writeFileSync(join(cwd,"brief.md"),"Keyboard support");
			return {...ready,artifacts:["brief.md"]};
		}
		if (packet.stage==="requirements" || packet.probe) {
			assert.equal(packet.artifacts[0].path,"brief.md");
			assert.equal(packet.goal,"Build the homepage");
			if(packet.probe) assert.equal(write,false);
			else assert.equal(packet.alternatives.length,2);
			return ready;
		}
		return {...ready,status:"demo"};
	});
	assert.deepEqual(seen,["discovery","requirements","requirements","requirements","design","design","design"]);
	assert.equal(loadTask("homepage").status,"blocked");
    await assert.rejects(runtime(["card","homepage","--feedback","continue"]),/only a task ID/);
    assert.equal(loadTask("homepage").status,"blocked");
	assert.ok(loadTask("homepage").roles.includes("reviewer"));
});
test("[stage-runtime] Reject stale work",async t=>{
	fixture(t);
	await assert.rejects(runtime(["run","fix","Fix typo in README","--budget","1"],async ({cwd})=>{
		writeFileSync(join(cwd,"brief.md"),"one");
		return {...ready,artifacts:["brief.md"]};
	}),/budget/);
	appendFileSync(".work/trees/fix/brief.md","two");
	await assert.rejects(runtime(["run","fix"],async()=>assert.fail()),/Stale/);
});
test("[stage-runtime] Stop uncertain dispatch",async t=>{
	fixture(t);
	await assert.rejects(runtime(["run","retry","Fix typo in README"],async()=>{throw Error("transport");}),/transport/);
	await assert.rejects(runtime(["run","retry"],async()=>assert.fail()),/Uncertain dispatch/);
});
test("[stage-runtime] Keep independent review",()=>{
	const policy=JSON.parse(readFileSync(".agents/strategies.json"));
	assert.equal(selectStrategy(policy,{route:"feature",risk:"medium"}).strategy,"double");
	assert.throws(()=>selectStrategy(policy,{route:"feature",risk:"low"},"plain"));
});

test("[role-sandbox] Respect a stricter implementation role",async t=>{
	fixture(t);
	appendFileSync(".codex/agents/implementer.toml",'\nsandbox_mode = "read-only"\n');
	await runtime(["run","restrict","Fix typo in README"],async ({packet,write})=>{
		assert.equal(packet.stage,"implement");
		assert.equal(write,false);
		assert.equal(packet.sandbox,"read-only");
		return {...ready,status:"blocked"};
	});
});
