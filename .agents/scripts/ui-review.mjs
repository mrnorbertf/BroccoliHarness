import { createHash } from "node:crypto";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { resolve } from "node:path";
import { ensure } from "./tasks.mjs";
import { screenshot } from "./ui-images.mjs";

const decisions = ["direction", "rationale", "journey", "mechanism"];
const audits = ["webAudit", "accessibilityAudit", "mechanismResult"];
const choices = ["guide", "tokens", "component", "accessibility"];
const observations = ["narrow", "wide", "readability", "contrast", "grid", "focus", "action", "expected", "actual", "keyboard", "recovery", "motion"];
const slug = /^[a-z][a-z0-9-]{0,62}$/;
export const digest = data => createHash("sha256").update(JSON.stringify(data)).digest("hex");
export const validText = value => typeof value === "string" && value.trim().length >= 3 &&
	!/^(pass(ed)?|done|n\/a|none|todo|skipped|not tested|unknown)$/i.test(value.trim());

export function uiInstructions(stage) {
	return "Use --ds JSON with surfaces[]. Each surface needs id, " +
		(stage === "verify" ? [...observations, ...audits].join(", ") + ", reviewed. Include reviewer and verdict=pass at root."
			: [...choices, ...decisions].join(", ") + ", states, persistence. For native scope include nativePlan and platform (native or web) per surface.") + " See docs/ui-review.md.";
}

export function validateRecord(stage, text, scope = []) {
	let data;
	try { data = JSON.parse(text); } catch { throw Error(uiInstructions(stage)); }
	const methods = stage === "verify" ? audits : decisions;
	const fields = stage === "verify" ? observations : choices;
	if (stage !== "verify" && scope.includes("native"))
		ensure(Array.isArray(data?.surfaces) && data.surfaces.some(s => s?.platform === "native"), "Missing native surface and nativePlan");
	ensure(Array.isArray(data?.surfaces) && data.surfaces.length &&
		new Set(data.surfaces.map(s=>s?.id)).size === data.surfaces.length, uiInstructions(stage));
	if (stage === "verify")
		ensure(data.verdict === "pass" && validText(data.reviewer), "Visual and functional review must pass with a named reviewer");
	for (const surface of data.surfaces) {
		ensure(typeof surface?.id === "string" && slug.test(surface.id), "Invalid surface id");
		for (const key of fields) ensure(validText(surface[key]), "Missing " + surface.id + " observation " + key + ". " + uiInstructions(stage));
		if (stage !== "verify") {
			ensure(surface.platform === undefined || ["web", "native"].includes(surface.platform), "Unknown UI platform");
			if (surface.platform === "native")
				ensure(scope.includes("native") && validText(surface.nativePlan) && surface.nativePlan.trim().length >= 12,
					"Use native scope and provide a device-specific nativePlan");
		}
		const seen = new Set(fields.map(key => surface[key].trim().toLowerCase()));
		for (const key of methods) {
			const value = surface[key];
			ensure(validText(value) && value.trim().length >= 12 && !seen.has(value.trim().toLowerCase()),
				"Missing or repeated " + surface.id + " skill evidence: " + key + ". " + uiInstructions(stage));
			seen.add(value.trim().toLowerCase());
		}
		ensure(new Set(fields.map(key => surface[key].trim().toLowerCase())).size >= fields.length - 1,
			"Record specific observations for each UI field");
		if (stage === "verify") {
			ensure(surface.narrow.trim() !== surface.wide.trim() && surface.action.trim() !== surface.actual.trim() &&
				/^[0-9a-f]{64}$/.test(surface.reviewed), "Record distinct findings and the reviewed capture digest");
		} else {
			const {states, persistence} = surface;
			ensure(Array.isArray(states) && states.every(k=>typeof k==="string" && slug.test(k) && k !== "reopened") &&
				states[0] === "initial" && states.includes("failure") && states.at(-1) === "success" &&
				new Set(states).size === states.length && (persistence === true || validText(persistence)),
				"List initial, failure, success and indicate persistence=true or explain why reopening is inapplicable");
		}
	}
	return data.surfaces;
}

export function designFor(state) {
	return validateRecord("design",state.history.findLast(e=>e.action==="pass" && e.stage==="design")?.ds, state.scope);
}

export function screenshots(state, text) {
	const start = state.history.findLast(e => ["pass", "resume", "back", "replan"].includes(e.action));
	const since = Date.parse(start?.at ?? state.history[0].at);
	const designs = designFor(state);
	ensure(!designs.some(s => s.platform === "native"), "Native acceptance requires a device or simulator. Browser evidence cannot approve native UI");
	const reviews = validateRecord("verify",text);
	ensure(reviews.length === designs.length, "Review every approved surface");
	const dir = ".work/ui-review/" + state.change + "/";
	const shots = [];
	for (const design of designs) {
		const { id, states, persistence } = design;
		const review = reviews.find(r=>r.id===id);
		ensure(review, "Missing review for " + id);
		const path = dir + id + ".json";
		const stat = lstatSync(path,{throwIfNoEntry:false});
		ensure(stat?.isFile() && realpathSync(path)===resolve(path) && stat.size<=1024*1024 &&
			Math.ceil(stat.mtimeMs)>=since,"Missing or stale UI browser capture " + path);
		const record = JSON.parse(readFileSync(path,"utf8"));
		ensure(record.revision === state.revision && record.change === state.change && record.design === digest(design),
			"UI browser capture has a different revision or design");
		ensure(validText(record.browser) && validText(record.url) && typeof record.path === "string",
			"Missing browser or application context for " + id);
		ensure(review.reviewed === digest(record), "Confirm reviewed digest for " + id);
		for (const width of ["narrow","wide"]) {
			const journey = record[width];
			const expected = persistence === true ? [...states,"reopened"] : states;
			ensure(Array.isArray(journey) && journey.length===expected.length, "Incomplete UI journey on " + id);
			let keyboard = false;
			const images = new Set();
			for (const [i, step] of journey.entries()) {
				const name = expected[i];
				ensure(step.state===name && step.actual===step.expected && typeof step.actual==="string" && step.actual.trim() &&
					Array.isArray(step.steps) && typeof step.selector==="string" && step.selector.trim() && step.overflow===false, "Unobserved or failed UI outcome " + id + "/" + name);
				if (name==="reopened") ensure(step.steps[0]?.reload && step.actual===journey[i-1].actual,"Reopening lost the outcome");
				if (["failure","success"].includes(name)) ensure(step.steps.some(s=>s.press || s.click || s.fill!==undefined), "Missing action or retry " + id);
				if (step.steps.some(s=>s.press) && step.focused && validText(step.focusSnapshot)) keyboard=true;
				const shot = screenshot(dir+id+"-"+name+"-"+width+".png",width==="narrow",since);
				ensure(shot.sha256===step.sha256,"Browser image changed " + shot.file);
				images.add(shot.sha256);
				shots.push({...shot,surface:id,state:name});
			}
			ensure(keyboard && images.size>=3 && journey.find(s=>s.state==="failure").actual !== journey.at(-1).actual,
				"Missing keyboard interaction or visible state changes on " + id);
		}
	}
	return shots;
}
