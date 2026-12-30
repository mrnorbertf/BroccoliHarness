import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { once } from "node:events";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { capture } from "../.agents/scripts/ui-capture.mjs";
import { design, observations } from "./ui-fixture.mjs";

export async function observeCapture(cwd, dir, phase) {
	const { chromium } = createRequire(cwd + "/package.json")("@playwright/test");
	const server = createServer((req, res) => {
		res.setHeader("Content-Type","text/html");
		res.end(`<body style="font:22px Arial"><h1>Tasks</h1><button>Save</button><p>Ready</p>
		<script>const p=document.querySelector('p');if(localStorage.saved)p.textContent='Saved';
		document.querySelector('button').onclick=function(){if(p.textContent==='Ready')p.textContent='Retry needed';else{
				this.setAttribute('aria-disabled','true');
				setTimeout(()=>{this.removeAttribute('aria-disabled');localStorage.saved='yes';p.textContent='Saved'},120)
			}}</script>`);
	}).listen(0, "127.0.0.1");
	await once(server, "listening");
	const prev = process.cwd();
	process.chdir(dir);
	try {
		const state = { change: "demo", revision: "r1", history: [{action:"pass",stage:"design",at:new Date().toISOString(),ds:design}] };
		const steps = [{ press: "Tab" },{ press: "Enter" }];
		const recipes = { tasks: { path:"/", initial:{ selector:"p", text:"Ready" },
			failure:{ steps, selector:"p", text:"Retry needed" }, success:{ steps:[{press:"Enter"}], selector:"p", text:phase==="failure"?"Never saved":"Saved" } } };
		const url = "http://127.0.0.1:" + server.address().port;
		const reviews = await capture(chromium, state, url, recipes);
		const record = JSON.parse(readFileSync(".work/ui-review/demo/tasks.json", "utf8"));
		assert.deepEqual(Object.keys(record).slice(-2), ["narrow", "wide"]);
		for (const width of ["narrow", "wide"]) {
			const success = record[width].find(row=>row.state==="success");
			assert.match(success.focusSnapshot, /button "Save"/);
			assert.doesNotMatch(success.focusSnapshot, /disabled/);
		}
		const ds = JSON.stringify({ ...observations, surfaces:[{...observations.surfaces[0], reviewed: reviews.tasks}] });
		return {state,ds};
	} finally {
		server.close();
		process.chdir(prev);
	}
}
