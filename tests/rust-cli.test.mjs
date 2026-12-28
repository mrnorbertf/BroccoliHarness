import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import { parse } from "yaml";

const target = resolve("target/broccoli-cli");
const binary = join(target,"debug","broccoli");
const env = {...process.env, BROCCOLI_NATIVE_ONLY:"1"};
delete env.BROCCOLI_STAGE_WORKER;
delete env.BROCCOLI_EXPECT;
const run = (cwd, args, options = {}) => spawnSync(binary, args, {cwd, encoding:"utf8", env, ...options});
const ok = result => {
  assert.equal(result.status, 0, result.error?.message ?? result.stderr);
  return result.stdout;
};
test.before(()=>{
  ok(spawnSync("cargo",["build","--manifest-path",".agents/cli/Cargo.toml","--target-dir",target,"--locked"],{encoding:"utf8"}));
});
function fixture(t) {
  const cwd = mkdtempSync(join(tmpdir(), "broccoli-native-"));
  t.after(()=>rmSync(cwd,{recursive:true,force:true}));
  for (const file of [".agents/stages", ".agents/workflows", ".agents/skill-sources.yaml", ".agents/role-sources.yaml", ".codex/agents", "ROADMAP.md"])
    cpSync(file,join(cwd,file),{recursive:true});
  mkdirSync(join(cwd,".work"));
  const git = (...args) => ok(spawnSync("git", args, {cwd,encoding:"utf8"})).trim();
  git("init","-q");
  writeFileSync(join(cwd,".gitignore"),".work/\n");
  git("add",".");
  git("-c","user.name=Fixture","-c","user.email=test@example.org","commit","-qm","test");
  return {cwd,revision:git("rev-parse","HEAD")};
}

test("[rust-cli] Resume a workflow after a lost response",t=>{
  const {cwd,revision}=fixture(t);
  const path=join(cwd,".work/example.yaml");
  const initial={version:1,change:"example",route:"feature",mode:"solo",stage:"implement",status:"active",revision,history:[{action:"start"}]};
  writeFileSync(path,JSON.stringify(initial));
  const event={action:"work",stage:"implement",agent:"lead",role:"lead",revision,attempt:0,id:"one",result:"Review"};
  const args=["workflow","event","example",JSON.stringify(event)];
  const read=()=>readFileSync(path,"utf8");
  const before=read();
  const denied=run(cwd,args,{env:{...env,BROCCOLI_STAGE_WORKER:"1"}});
  assert.match(denied.stderr,/Stage workers/);
  writeFileSync(join(cwd,".work/example.writer"),"busy");
  assert.match(run(cwd,args).stderr,/Busy checkpoint/);
  rmSync(join(cwd,".work/example.writer"));
  assert.equal(read(),before);
  ok(run(cwd,args));
  const saved=read();
  assert.equal(parse(saved).history.length,2);
  assert.match(ok(run(cwd,args)),/Already recorded/);
  assert.match(run(cwd,[...args.slice(0,-1),JSON.stringify({...event,result:"other"})]).stderr,/Conflicting event ID/);
  assert.equal(read(),saved);
  const js=resolve(".agents/scripts/workflow.mjs");
  assert.match(ok(spawnSync(process.execPath,[js,...args.slice(1)],{cwd,env,encoding:"utf8"})),/Already recorded/);
  ok(run(cwd,["workflow","finish","example","lead","Reviewed"]));
  assert.equal(parse(read()).history.length,3);
  const closed=parse(read());
  closed.status="done";
  closed.stage="deliver";
  closed.history.push({action:"pass",stage:"deliver",result:"Shipped"});
  writeFileSync(path,JSON.stringify(closed));
  const delivered=read();
  assert.match(run(cwd,args,{env:{...env,BROCCOLI_EXPECT:"stale"}}).stderr,/Checkpoint or candidate changed/);
  assert.match(ok(run(cwd,args)),/Already recorded/);
  assert.match(run(cwd,[...args.slice(0,-1),JSON.stringify({...event,result:"other"})]).stderr,/Conflicting event ID/);
  assert.match(run(cwd,["workflow","work","example","lead","lead","New work"]).stderr,/Route completed/);
  assert.equal(read(),delivered);
});
test("[rust-cli] Read and validate the same project",t=>{
  const {cwd}=fixture(t);
  for(const args of [["plan","Validate a project"],["roadmap","check"],["roadmap","next"],["roadmap","status"],["workflow","skills","implement","backend"],["workflow","roles","verify"]]){
    const actual=ok(run(cwd,args));
    const expected=ok(spawnSync(process.execPath,[resolve(".agents/scripts/"+args[0]+".mjs"),...args.slice(1)],{cwd,env,encoding:"utf8"}));
    assert.equal(actual,expected);
  }
});

test("[rust-cli] Compare generated project files and protect an existing target",t=>{
  const {cwd}=fixture(t);
  const dest=join(cwd,"native");
  const legacy=join(cwd,"legacy");
  const args=["generator","create","example","--out",dest];
  ok(run(cwd,args));
  assert.match(run(cwd,args).stderr,/already exists/);
  ok(spawnSync(process.execPath,[resolve("scripts/broccoli.mjs"),"create","example","--out",legacy],{cwd,encoding:"utf8"}));
  const files=readFileSync("templates/files.txt","utf8").trim().split("\n");
  for(const name of [...files,".agents/VERSION",".agents/managed.json","broccoli.yaml"]){
    const read=dir=>readFileSync(join(dir,name),"utf8");
    if(name==="broccoli.yaml")assert.deepEqual(parse(read(dest)),parse(read(legacy)));
    else assert.equal(read(dest),read(legacy),name);
  }
  ok(run(dest,["roadmap","check"]));
  ok(spawnSync("cargo", ["check","--locked","--offline","--manifest-path",".agents/cli/Cargo.toml","--target-dir",target], {cwd:dest,encoding:"utf8"}));
  ok(run(dest,["workflow","start","sample","research","Inspect","--mode","solo","--worktree","off"]));
  assert.match(ok(run(dest,["workflow","status","sample"])), /Inspect/);
});

test("[rust-cli] Record native research and recover after a blocker",t=>{
  const {cwd}=fixture(t);
  writeFileSync(join(cwd,"package.json"),JSON.stringify({version:"1.0.0"}));
  const workflow=(action,...args)=>ok(run(cwd,["workflow",action,"trial",...args]));
  workflow("start","research","Inspect","--mode","solo");
  workflow("block","No inputs");
  assert.match(workflow("status"),/resolve the blocker/);
  workflow("resume","Found inputs");
  for(const evidence of ["Sources","Evidence","Comparison","Conclusion"])workflow("pass",evidence);
  const state=parse(readFileSync(join(cwd,".work/trial.yaml"),"utf8"));
  assert.equal(state.status,"done");
  assert.equal(state.history.length,7);
  const report=join(cwd,".work/reports/trial/report.md");
  const before=readFileSync(report,"utf8");
  assert.match(before,/Conclusion/);
  const js=resolve(".agents/scripts/workflow.mjs");
  ok(spawnSync(process.execPath,[js,"report","trial"],{cwd,env,encoding:"utf8"}));
  assert.equal(readFileSync(report,"utf8"),before);
});

test("[rust-cli] Exercise skill selection and a standalone project",t=>{
  const {cwd}=fixture(t);
  const create=(name,...flags)=>ok(run(cwd,["generator","create",name,...flags]));
  create("filtered","--skills","roadmap");
  const filtered=join(cwd,"filtered");
  ok(run(filtered,["workflow","check"]));
  ok(run(cwd,["generator","upgrade",filtered,"--dry-run"]));
  create("standalone","--no-engine");
  const standalone=JSON.parse(readFileSync(join(cwd,"standalone/package.json")));
  assert.ok(!standalone.scripts.workflow);
  assert.ok(standalone.scripts.check.includes("cargo test"));
});

test("[rust-cli] Keep QA observations public and tied to the current attempt", t => {
  const {cwd, revision} = fixture(t);
  const path = join(cwd, ".work/example.yaml");
  const state = {version:1, change:"example", route:"feature", mode:"solo",
    stage:"verify", status:"active", revision, history:[{action:"start"}], scenarios:["Create"]};
  writeFileSync(path, JSON.stringify(state));
  const observe = text => run(cwd, ["workflow","observe","example","Create",text]);
  const handoff = () => JSON.parse(ok(run(cwd, ["workflow","handoff","example","--qa"])));
  assert.equal(observe("token exposed").status, 1);
  assert.equal(readFileSync(path,"utf8"), JSON.stringify(state));
  ok(observe("First run"));
  ok(observe("Created a project"));
  assert.equal(parse(readFileSync(path,"utf8")).qa.lead.length, 1);
  assert.equal(handoff().rows[0].observation, "Created a project");
  writeFileSync(join(cwd,"new-input"), "changed");
  assert.equal(handoff().rows[0].source, "gap");
});

test("[rust-cli] Replay lead events across runtimes without moving twice", t => {
  const {cwd,revision}=fixture(t);
  const file=join(cwd,".work/trial.yaml");
  const state=()=>parse(readFileSync(file,"utf8"));
  const js=resolve(".agents/scripts/workflow.mjs");
  ok(run(cwd,["workflow","start","trial","research","Review","--mode","solo"]));
  const replay=(action,id)=>{
    const current=state();
    const event={id,stage:current.stage,attempt:current.history.length-1,action,agent:"lead",revision,
      result:"Public evidence",usage:{model:"local",inputTokens:20,costUsd:0.000001}};
    const args=["event","trial",JSON.stringify(event)];
    ok(run(cwd,["workflow",...args]));
    const saved=readFileSync(file,"utf8");
    assert.match(ok(run(cwd,["workflow",...args])),/Already recorded/);
    assert.match(ok(spawnSync(process.execPath,[js,...args],{cwd,env,encoding:"utf8"})),/Already recorded/);
    assert.equal(readFileSync(file,"utf8"),saved);
  };
  replay("block","pause");
  ok(run(cwd,["workflow","resume","trial","Resolved"]));
  replay("pass","advance");
  assert.equal(state().history.length,4);
});

test("[rust-cli] Pin workflow extensions and reject changed stage guides", t => {
  const {cwd}=fixture(t);
  const put=(name,body)=>{
    const path=join(cwd,".broccoli",name);
    mkdirSync(join(path,".."),{recursive:true});
    writeFileSync(path,body);
  };
  put("config.yaml","version: 1\nscopes: [media]\n");
  put("stages/playback/CONTEXT.md","[qa](../../../.codex/agents/qa.toml) owns playback.");
  put("workflows/media-feature.yaml","id: media-feature\nextends: feature\nscopes: [media]\nstages:\n  - {insert: playback, after: design}\n");
  const workflow=(...args)=>run(cwd,["workflow",...args]);
  ok(workflow("start","studio","adaptive","Review playback","--workflow","media-feature","--worktree","off"));
  const path=join(cwd,".work/studio.yaml");
  const before=readFileSync(path,"utf8");
  assert.equal(parse(before).workflowOwners.playback,"qa");
  const js=resolve(".agents/scripts/workflow.mjs");
  ok(spawnSync(process.execPath,[js,"status","studio"],{cwd,env,encoding:"utf8"}));
  put("stages/playback/CONTEXT.md","[qa](../../../.codex/agents/qa.toml) changed.");
  assert.match(workflow("pass","studio","Review").stderr,/extension changed/);
  assert.equal(readFileSync(path,"utf8"),before);
});

test("[rust-cli] Share batch checks and preserve failed expectations", () => {
  const result = spawnSync(process.execPath, ["--test","tests/acceptance-proof.test.mjs"], {
    env: {...env, BROCCOLI_TEST_BINARY:binary, NODE_TEST_CONTEXT:undefined},
    encoding:"utf8", timeout:120000,
  });
  assert.equal(result.status,0,result.error?.message ?? result.stdout + result.stderr);
});

test("[rust-cli] Run locked Rust unit tests", () => {
  const result = spawnSync("cargo",["test","--locked","--offline","--manifest-path",".agents/cli/Cargo.toml","--target-dir",target],
    {encoding:"utf8",env});
  assert.equal(result.status,0,result.error?.message ?? result.stdout + result.stderr);
});

test("[rust-cli] Keep the launcher and the template inventory in sync", () => {
  const inventory = readFileSync("templates/files.txt","utf8").trim().split("\n");
  const sources = readdirSync(".agents/cli/src", {recursive:true})
    .filter(path=>path.endsWith(".rs")).map(path=>".agents/cli/src/"+path.replaceAll("\\","/"));
  const expected = [".agents/cli/run.sh",".agents/cli/Cargo.toml",".agents/cli/Cargo.lock",...sources];
  assert.deepEqual(inventory.filter(path=>path.startsWith(".agents/cli/")).sort(), expected.sort());
  const missing = spawnSync("sh", [resolve(".agents/cli/run.sh"),"roadmap","check"],
    {cwd:target,env,encoding:"utf8"});
  assert.equal(missing.status,1);
  assert.match(missing.stderr,/native:build/);
});

test("[rust-default] Build on first use and rebuild stale inputs", t => {
  const cwd = mkdtempSync(join(tmpdir(), "broccoli-launch-"));
  t.after(() => rmSync(cwd, {recursive:true,force:true}));
  mkdirSync(join(cwd,".agents/cli/src"), {recursive:true});
  mkdirSync(join(cwd,".agents/scripts"));
  writeFileSync(join(cwd,".agents/cli/Cargo.toml"), "");
  writeFileSync(join(cwd,".agents/scripts/roadmap.mjs"), 'console.log("js")');
  const stub = join(cwd,"cargo");
  writeFileSync(stub, `#!/bin/sh
set -eu
echo "$@" >> builds
mkdir -p target/broccoli-cli/release
printf '%s\\n' '#!/bin/sh' 'echo "native $1 $2"' > target/broccoli-cli/release/broccoli
chmod +x target/broccoli-cli/release/broccoli
`, {mode:0o755});
  const launch = (flags={}) => spawnSync("sh",[resolve(".agents/cli/run.sh"),"roadmap","check"],{
    cwd,encoding:"utf8",env:{...process.env,PATH:cwd+":"+process.env.PATH,
      BROCCOLI_USE_JS:"",BROCCOLI_NATIVE_ONLY:"",...flags}
  });
  assert.equal(ok(launch()).trim(),"native roadmap check");
  assert.equal(ok(launch()).trim(),"native roadmap check");
  assert.equal(readFileSync(join(cwd,"builds"),"utf8").trim().split("\n").length,1);
  utimesSync(join(cwd,"target/broccoli-cli/release/broccoli"),1,1);
  writeFileSync(join(cwd,".agents/cli/src/main.rs"),"changed");
  writeFileSync(stub,"#!/bin/sh\nexit 42\n");
  assert.equal(launch().status,42);
  assert.equal(ok(launch({BROCCOLI_USE_JS:"1"})).trim(),"js");
});
