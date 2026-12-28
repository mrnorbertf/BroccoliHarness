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
		document.querySelector('button').onclick=()=>{if(p.textContent==='Ready')p.textContent='Retry needed';else{localStorage.saved='yes';p.textContent='Saved'}}</script>`);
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
		const ds = JSON.stringify({ ...observations, surfaces:[{...observations.surfaces[0], reviewed: reviews.tasks}] });
		return {state,ds};
	} finally {
		server.close();
		process.chdir(prev);
	}
}
