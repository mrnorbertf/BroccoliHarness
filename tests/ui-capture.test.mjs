import test from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, mkdtempSync, rmSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { once } from "node:events";
import { capture } from "../.agents/scripts/ui-capture.mjs";
import { screenshots, validateRecord } from "../.agents/scripts/ui-review.mjs";
import { design, observations } from "./ui-fixture.mjs";

test("reject one review for two surfaces and unobserved verdicts", () => {
	const fields = JSON.parse(design).surfaces[0];
	assert.throws(() => validateRecord("design", JSON.stringify({ surfaces: [fields, fields] })));
	assert.throws(() => validateRecord("verify", JSON.stringify({ ...observations, surfaces: [] })));
});

test("capture the running UI, reload, recover and inspect local pixel changes", async t => {
	let chromium;
	try { ({ chromium } = createRequire(import.meta.url)(process.env.BROCCOLI_TEST_PLAYWRIGHT || "@playwright/test")); }
	catch (err) {
		if (err.code !== "MODULE_NOT_FOUND" || process.env.BROCCOLI_TEST_PLAYWRIGHT) throw err;
		return t.skip("Run in a checkout with Playwright installed");
	}
	const server = createServer((req, res) => {
		res.setHeader("Content-Type","text/html");
		res.end(`<body style="font:22px Arial"><h1>Tasks</h1><button>Save</button><p>Ready</p>
		<script>const p=document.querySelector('p');if(localStorage.saved)p.textContent='Saved';
		document.querySelector('button').onclick=()=>{if(p.textContent==='Ready')p.textContent='Retry needed';else{localStorage.saved='yes';p.textContent='Saved'}}</script>`);
	}).listen(0, "127.0.0.1");
	await once(server, "listening");
	const dir = mkdtempSync(join(tmpdir(), "ui-capture-"));
	const prev = process.cwd();
	process.chdir(dir);
	t.after(() => { server.close(); process.chdir(prev); rmSync(dir,{recursive:true,force:true}); });
	const state = { change: "demo", revision: "r1", history: [{action:"pass",stage:"design",at:new Date().toISOString(),ds:design}] };
	const steps = [{ press: "Tab" },{ press: "Enter" }];
	const recipes = { tasks: { path:"/", initial:{ selector:"p", text:"Ready" },
		failure:{ steps, selector:"p", text:"Retry needed" }, success:{ steps:[{press:"Enter"}], selector:"p", text:"Saved" } } };
	const url = "http://127.0.0.1:" + server.address().port;
	const reviews = await capture(chromium, state, url, recipes);
	const ds = JSON.stringify({ ...observations, surfaces:[{...observations.surfaces[0], reviewed: reviews.tasks}] });
	assert.equal(screenshots(state, ds).length,8);
	assert.throws(() => screenshots({...state,revision:"stale"}, ds), /revision/);
	const base = "changes/demo/approved";
	mkdirSync(base, {recursive:true});
	writeFileSync(base+"/tasks-success-wide.png",readFileSync(".work/ui-review/demo/tasks-initial-wide.png"));
	await capture(chromium,state,url,recipes);
	assert.ok(readFileSync(".work/ui-review/demo/tasks-success-wide-detail.png").length>100);
	assert.throws(()=>screenshots(state,ds),/reviewed|digest/);
	recipes.tasks.success.text = "Never saved";
	await assert.rejects(capture(chromium,state,url,recipes), /Reproduction/);
	const failed = readdirSync(".work/ui-review/demo").filter(name=>name.startsWith("failure-"));
	assert.equal(failed.length,2);
	for (const folder of failed) {
		const path = ".work/ui-review/demo/"+folder;
		assert.equal(JSON.parse(readFileSync(path+"/reproduce.json","utf8")).actual,"Saved");
		assert.ok(readFileSync(path+"/failure.png").length>100);
	}
	assert.throws(()=>screenshots(state,ds));
});
