import { lstatSync, mkdirSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { stringify } from "yaml";
import { localPreferences, milestones, resolveExtensions } from "./extensions.mjs";
import { validateChecks } from "./check-inventory.mjs";
import { loadProfile } from "./profile.mjs";
import { plan } from "./plan.mjs";
import { ensure, projectOwner, projectRoute, roleGuide, stageGuide } from "./tasks.mjs";
import { project } from "./guidance.mjs";

function validate(root) {
	const ext = resolveExtensions(root);
	const files = project(root);
	for (const name of Object.keys(milestones)) projectRoute(name,files.read,stage =>
		projectOwner(stage,files.read,files.local));
	for (const {owner} of Object.values(ext.stages))
		ensure(files.local(roleGuide(owner,ext)), "Missing role " + owner);
	if (ext.profile) loadProfile(join(root,ext.profile));
	validateChecks(root);
	localPreferences(root);
	return ext;
}

function scaffold(type,id,options,ext) {
	ensure(typeof id === "string" && /^[a-z][a-z0-9-]{0,62}$/.test(id), "Invalid extension name");
	const fields = {role:[], stage:["owner"], skill:["scope","stages"], workflow:["extends","scope","insert","after"]};
	ensure(Object.hasOwn(fields,type) && Object.keys(options).every(k=>fields[type].includes(k)),
		"Use add role, stage, skill or workflow with applicable flags");
	const scopes = options.scope?.split(",") ?? [];
	switch (type) {
		case "role":
			return ["roles/"+id+".toml", 'name = "'+id+'"\ndescription = "Review '+id+' evidence"\nsandbox_mode = "read-only"\ndeveloper_instructions = "Read the assigned contract and report observations, gaps and blockers."\n'];
		case "stage": {
			const role = options.owner ?? "reviewer";
			ensure(/^[a-z]+$/.test(role),"Invalid role");
			const link = Object.hasOwn(ext.roles,role) ? "../../roles/"+role+".toml" : "../../../.codex/agents/"+role+".toml";
			return ["stages/"+id+"/CONTEXT.md","# "+id+"\n\n["+role+"]("+link+") owns this stage.\n\nRead the task and accepted inputs. Report the decision, supporting evidence and unresolved risks. Block if required evidence is missing.\n"];
		}
		case "skill": {
			const meta = {name:id,description:"Apply "+id+" project guidance",scopes:scopes.length?scopes:["web"],
				stages:(options.stages ?? "implement").split(",")};
			return ["skills/"+id+"/SKILL.md","---\n"+stringify(meta)+"---\n\nCheck the project guidance and provide evidence for the relevant criteria.\n"];
		}
		case "workflow":
			ensure(Boolean(options.insert)===Boolean(options.after),"Pair --insert with --after");
			return ["workflows/"+id+".yaml",stringify({id,extends:options.extends ?? "feature",scopes,
				stages:options.insert?[{insert:options.insert,after:options.after}]:[]})];
	}
}

function add(root,path,body) {
	const created = [];
	let parent = root, written;
	try {
		const parts = (".broccoli/"+path).split("/");
		for (const part of parts.slice(0,-1)) {
			parent = join(parent,part);
			const stat = lstatSync(parent,{throwIfNoEntry:false});
			if (!stat) { mkdirSync(parent); created.push(parent); }
			else ensure(stat.isDirectory(), "Unsafe extension directory");
		}
		const output = join(parent,parts.at(-1));
		writeFileSync(output,body,{flag:"wx"});
		written = output;
		validate(root);
		console.log(output);
	} catch (error) {
		if (written) rmSync(written,{force:true});
		for (const dir of created.reverse()) {
			try { rmdirSync(dir); } catch { /* Leave concurrent additions alone. */ }
		}
		throw error;
	}
}

export function extensionCLI([verb,type,id,...args],root=process.cwd()) {
	root = resolve(root);
	ensure(lstatSync(root).isDirectory(), "Expected a local project directory");
	const ext = validate(root);
	if (verb==="validate" && !type) return console.log("Extensions valid",ext.digest);
	const {values} = parseArgs({args, options:Object.fromEntries(
		["extends","owner","scope","stages","insert","after"].map(k=>[k,{type:"string"}]))});
	if (verb==="add") return add(root,...scaffold(type,id,values,ext));
	ensure(verb==="inspect" && type==="workflow" && id && Object.keys(values).every(k=>k==="scope"),
		"Expected validate, add TYPE NAME or inspect workflow NAME [--scope TAGS]");
	const variant = Object.hasOwn(ext.workflows,id) ? ext.workflows[id] : undefined;
	ensure(variant || Object.hasOwn(milestones,id), "Unknown workflow");
	const base = variant?.extends ?? id;
	const files = project(root);
	const stages = variant?.stages ?? projectRoute(base,files.read,()=>{});
	const result = plan({root,goal:"Inspect selected workflow",route:base,workflow:variant?id:undefined,
		scopes:values.scope?.split(","),mode:"team",size:"medium",autoWorkflow:false});
	ensure(!result.blockers.length,result.blockers.join(". "));
	const owners = stages.map(stage=>{
		const role = ext.stages[stage]?.owner ?? projectOwner(stage,files.read,files.local);
		return {stage,owner:role,contract:stageGuide(stage,ext),roleGuide:roleGuide(role,ext),
			skills:result.stageSkills[stage] ?? []};
	});
	console.log(JSON.stringify({id,base,source:variant?".broccoli/workflows/"+id+".yaml":".agents/workflows/"+base+".yaml",
		scopes:result.scopes,stages:owners,knowledge:ext.knowledge,profile:ext.profile,
		strategies:ext.strategies,preferences:localPreferences(root),digest:ext.digest},null,2));
}

if (import.meta.main) {
	try { extensionCLI(process.argv.slice(2)); }
	catch (error) { console.error(error.message); process.exitCode = 1; }
}
