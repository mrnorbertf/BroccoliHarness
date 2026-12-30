import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parse } from "yaml";
import { ensure } from "./tasks.mjs";
import { designFor, digest } from "./ui-review.mjs";
import { compare, screenshot } from "./ui-images.mjs";

function local(value) {
	const url = new URL(value);
	return ["127.0.0.1","localhost","[::1]"].includes(url.hostname) && ["http:","https:"].includes(url.protocol);
}

async function journey(browser, url, recipe, design, width, dir, approved) {
	const context = await browser.newContext({viewport:{width:width==="narrow"?390:1280,height:844},reducedMotion:"reduce",serviceWorkers:"block"});
	const results = [];
	let page, current;
	try {
		await context.route("**/*",route=>local(route.request().url()) ? route.continue() : route.abort());
		page = await context.newPage();
		page.setDefaultTimeout(5000);
		const endpoint = new URL(recipe.path,url);
		ensure(endpoint.origin===new URL(url).origin,"Unexpected UI origin");
		await page.goto(endpoint.href);
		const states = design.persistence===true ? [...design.states,"reopened"] : design.states;
		for (const state of states) {
			const {selector,text,steps=[]} = state==="reopened" ? {...recipe.success,steps:[{reload:true}]} : recipe[state];
			current = { state, selector, text, steps };
			let focused = false, focusSnapshot;
			async function observeFocus() {
				if (focused || !await page.evaluate(()=>document.activeElement !== document.body && document.activeElement?.matches(":focus-visible"))) return;
				focusSnapshot = (await page.locator(":focus").first().ariaSnapshot()).split("\n")[0].slice(0, 256);
				focused = Boolean(focusSnapshot);
			}
			for (const op of steps) {
				if (op.reload) await page.reload();
				else if (op.press) {
					await page.keyboard.press(op.press);
					if (op !== steps.at(-1)) await observeFocus();
				} else if (op.click) await page.locator(op.click).click();
				else if (op.fill!==undefined) await page.locator(op.selector).fill(op.fill);
				else if (op.abort) await page.route(op.abort, route=>route.abort(),{times:1});
				else throw Error("Unknown UI operation in " + state);
			}
			const target = page.locator(selector);
			await target.waitFor({state:"visible"});
			await page.waitForFunction(({selector,text})=>document.querySelector(selector)?.innerText.trim()===text,{selector,text});
			if (["success", "reopened"].includes(state))
				ensure(!await target.evaluate(el => el.closest("button, [role=button], input, select, option") !== null),
					"Assert the action's visible effect outside its control");
			const actual = (await target.innerText()).trim();
			ensure(actual===text,"Unexpected result on " + design.id + "/" + state);
			// A final activation can temporarily disable its control while the request runs.
			if (steps.at(-1)?.press) await observeFocus();
			const overflow = await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth);
			const key = design.id+"-"+state+"-"+width;
			const file = dir+key+".png";
			const baseline = approved+key+".png";
			const narrow = width==="narrow";
			const bytes = await page.screenshot({scale:"css",animations:"disabled"});
			writeFileSync(file,bytes,{flag:"wx",mode:0o600});
			const shot = screenshot(file,narrow,0,true);
			const comparison = compare(shot,existsSync(baseline)?screenshot(baseline,narrow,0,true):null,dir+key);
			results.push({state,steps,selector,expected:text,actual,focused,focusSnapshot,overflow,sha256:shot.sha256,comparison});
			ensure(!overflow,"Horizontal overflow on " + key);
		}
		return results;
	} catch (error) {
		const folder = mkdtempSync(dir+"failure-"+design.id+"-"+width+"-");
		const actual = current && await page.locator(current.selector).innerText({timeout:500}).catch(()=>null);
		writeFileSync(folder+"/reproduce.json", JSON.stringify({
			path:recipe.path, width, surface:design.id, previous:results, current, actual, error:error.message,
		},null,2), {mode:0o600});
		if (page) await page.screenshot({path:folder+"/failure.png",timeout:2000}).catch(()=>{});
		throw new Error("Review failed. Reproduction and available screenshots in " + folder, {cause:error});
	} finally { await context.close(); }
}

function workerLimit() {
	const setting = process.env.BROCCOLI_UI_WORKERS ?? "2";
	ensure(setting === "1" || setting === "2", "BROCCOLI_UI_WORKERS must be 1 or 2");
	return Number(setting);
}

export async function captureWidths(visit, limit = workerLimit()) {
	const widths = ["narrow", "wide"];
	if (limit === 1) {
		for (const width of widths) await visit(width);
		return;
	}
	// Let every active context close before the browser is retired on failure.
	const results = await Promise.allSettled(widths.map(async width => visit(width)));
	for (const result of results) if (result.status === "rejected") throw result.reason;
}

export async function capture(chromium, state, url, recipes) {
	const limit = workerLimit();
	const {change,revision} = state;
	ensure(/^[a-z][a-z0-9-]{0,62}$/.test(change) && local(url),"Use a local synthetic application");
	const designs = designFor(state);
	ensure(!designs.some(s => s.platform === "native"), "Native surfaces require device evidence before acceptance");
	const dir = ".work/ui-review/"+change+"/";
	const approved = "changes/"+change+"/approved/";
	for (const part of [".work",".work/ui-review",dir.slice(0,-1)]) {
		if (!existsSync(part)) mkdirSync(part,{mode:0o700});
		ensure(lstatSync(part).isDirectory() && realpathSync(part)===resolve(part),"Unsafe capture directory");
	}
	for (const {id,states} of designs) {
		rmSync(dir+id+".json",{force:true});
		for (const name of [...states,"reopened"]) for (const width of ["narrow","wide"])
			for (const suffix of ["","-overview","-detail"])
				rmSync(dir+id+"-"+name+"-"+width+suffix+".png",{force:true});
	}
	const browser = await chromium.launch({headless:true});
	const reviews = {};
	try {
		// At most two live contexts. Never share cookies across widths or surfaces.
		for (const design of designs) {
			const {id} = design;
			const record = {change,revision,design:digest(design),browser:browser.version(),url,path:recipes[id].path,narrow:null,wide:null};
			await captureWidths(async width=>{
				record[width] = await journey(browser,url,recipes[id],design,width,dir,approved);
			}, limit);
			writeFileSync(dir+id+".json",JSON.stringify(record,null,2),{flag:"wx",mode:0o600});
			reviews[id] = digest(record);
		}
	} finally { await browser.close(); }
	return reviews;
}

if (import.meta.main) {
	const [id,url,file] = process.argv.slice(2);
	ensure(/^[a-z][a-z0-9-]{0,62}$/.test(id),"Use ui-capture.mjs ID LOCAL_URL RECIPE.json in the task tree");
	const checkpoint = existsSync(".work/"+id+".yaml") ? ".work/"+id+".yaml" : "../../"+id+".yaml";
	const state = parse(readFileSync(checkpoint,"utf8"));
	ensure(state.change===id && state.stage==="verify" && state.status==="active","Reach active verification before capture");
	const { chromium } = await import("@playwright/test");
	const reviews = await capture(chromium,state,url,JSON.parse(readFileSync(file,"utf8")));
	console.log(reviews);
	// A repeated run must execute every interaction. Only reuse the prior
	// visual observations when the complete current capture agrees.
	const previous = state.history.findLast(e => ["verify", "integration", "block"].includes(e.action));
	if (previous?.action === "verify" && previous.status === "active" && previous.revision === state.revision &&
		previous.screenshots?.some(shot => shot.surface)) {
		const accepted = JSON.parse(previous.ds);
		for (const surface of accepted.surfaces)
			if (surface.reviewed === reviews[surface.id])
				console.log("Identical reviewed surface", surface.id, JSON.stringify({
					reviewer: accepted.reviewer, narrow: surface.narrow, wide: surface.wide,
					readability: surface.readability, contrast: surface.contrast, grid: surface.grid, focus: surface.focus,
				}));
	}
}
