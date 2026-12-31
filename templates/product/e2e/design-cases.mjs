// Run from the generated product with its web dev server running.
// Send only the images to the reviewer. Keep the answer key outside the image folder.
import { chromium } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { join } from "node:path";
const [origin,output] = process.argv.slice(2);
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(origin) || !output) throw Error("Use a local origin and a fresh output directory");
mkdirSync(output);
const browser=await chromium.launch();
const key=[];
try {
	for (const [width,defects] of [[390,[]],[390,["clipped","nested"]],[1180,[]],[1180,["duplicate","competing"]],[920,[]],[920,["waste","hidden"]]]) {
		const page=await browser.newPage({viewport:{width,height:940},reducedMotion:"reduce"});
		await page.goto(origin+"/?catalog#workspace");
		const example=page.locator(".ds-example");
		await example.waitFor();
		await example.evaluate((el,issues)=>{
			const board=el.querySelector(".ds-scene-board");
			const form=el.querySelector("form");
			if(issues.includes("duplicate")){
				el.prepend(board.cloneNode(true));
				el.querySelector(".ds-project-heading").append(form.querySelector("button").cloneNode(true));
			}
			if(issues.includes("clipped")){
				board.style.cssText="max-width:108px;white-space:nowrap;overflow:hidden";
				for(const item of board.querySelectorAll("li")) item.style.minWidth="380px";
				for(let i=0;i<3;i++){
					const box=document.createElement("div");
					box.style.cssText="border:1px solid currentColor;padding:14px;border-radius:8px";
					form.replaceWith(box);
					box.append(form);
				}
			}
			if(issues.includes("waste")){
				board.style.cssText="min-height:340px;visibility:hidden";
			}
		},defects);
		const id=randomUUID().slice(0,8);
		await example.screenshot({path:join(output,id+".png")});
		key.push({id,defects});
		await page.close();
	}
	writeFileSync(output+".key.json",JSON.stringify(key),{flag:"wx"});
} finally {
	await browser.close();
}
