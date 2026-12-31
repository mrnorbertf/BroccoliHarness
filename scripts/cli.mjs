#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { mkdirSync, existsSync, readFileSync, realpathSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { createInterface } from "node:readline/promises";
import { parseArgs } from "node:util";
import { agents, profiles, detect, installed, manage, prepareRuntime } from "./adopt.mjs";
import { wizard } from "./wizard.mjs";
import { catalog, resolveSkills } from "./components.mjs";
import { withDistribution } from "./distribution.mjs";

const help = `Broccoli · workflow tools for coding agents

  broccoli                         guided installation in a terminal
  broccoli init [--no-engine] [--skills recommended|none|ID,ID] [--yes] [--agents codex,claude,cursor,other] [--profile recommended|minimal|custom]
  broccoli create NAME [--template react-rust|none] [--no-engine] [--skills recommended|none|ID,ID] [--out DIR] [--no-install]
  broccoli skills
  broccoli update [--engine|--no-engine] [--skills recommended|none|ID,ID] [--resume-workflows] [--dry-run]
  broccoli doctor [--fix]
  broccoli dashboard [--port 4317]
  broccoli uninstall --yes

With --profile custom use --checks lint,test,build to choose existing package scripts.
Run inside the target repository. Use --dry-run with init, update or uninstall.
Use --design-bundle DIR on create or init for local Refero sources and optional owner overrides.\nThe generator also accepts --config FILE, --design-md FILE and --brief TEXT --reference ID.`;

function run(command, args, cwd) {
	const result = spawnSync(command,args,{cwd,stdio:"inherit"});
	if (result.error || result.status !== 0) throw Error(result.error?.message ?? command + " exited " + result.status);
}

function dependencies(root) {
	const tools = ["git","graphify"];
	const info = detect(root);
	if (info.manager === "python") tools.push("python3");
	else if (info.manager !== "none") tools.push(info.manager);
	if (info.stack.includes("Rust") && !tools.includes("cargo")) tools.push("cargo");
	const missing = tools.filter(tool => spawnSync(tool, ["--version"], {timeout:5000,stdio:"ignore"}).status !== 0);
	for (const tool of missing) console.warn("Missing " + tool + (tool === "graphify" ? " · install uv tool install graphifyy==0.8.25 for linked changes" : ""));
	if (!existsSync(join(root,".git"))) console.warn("Initialize Git before isolated verification.");
	return missing;
}

async function choose(info, values, dryRun) {
	console.log("Detected · " + (info.stack.join(", ") || "existing project") + " · " + info.manager);
	let profile = values.profile ?? "recommended";
	let checks = values.checks;
	let selected = values.agents ?? info.agents.join(",");
	if (process.stdin.isTTY && process.stdout.isTTY && !values.yes && !dryRun) {
		const input = createInterface({input:process.stdin,output:process.stdout});
		try {
			if (!values.skills) values.skills = (await input.question("Skills (recommended, none or comma-separated IDs) [recommended] ")).trim() || "recommended";
			if (!values.profile) profile = (await input.question("Profile (" + profiles.join(", ") + ") [recommended] ")).trim() || profile;
			if (!values.agents) selected = (await input.question("Agents (" + agents.join(", ") + ") [" + selected + "] ")).trim() || selected;
			if (profile === "custom" && !checks && ["npm","pnpm","bun","yarn"].includes(info.manager))
				checks = (await input.question("Check scripts, comma separated [detected defaults] ")).trim();
		} finally { input.close(); }
	}
	if (checks && profile !== "custom") throw Error("Use --profile custom with --checks");
	return {profile,checks:checks ? checks.split(",").map(s=>s.trim()) : undefined,agents:selected.split(",").map(s=>s.trim().toLowerCase())};
}

async function main([command,...args]) {
	if ((!command || (command === "init" && !args.length)) && process.stdin.isTTY && process.stdout.isTTY) {
		const root = realpathSync(process.cwd());
		const skills = await withDistribution(source =>
			catalog(readFileSync(join(source, "templates/files.txt"), "utf8").split("\n")));
		// Choosing a new directory or skills alone must work regardless of the host stack.
		const detected = agents.filter(key => key !== "other" &&
			existsSync(join(root, {codex:"AGENTS.md",claude:"CLAUDE.md",cursor:".cursor"}[key])));
		const selection = await wizard({root, skills, agents:detected.length ? detected : ["codex"], existing:command === "init"});
		if (!selection) return;
		return main(selection);
	}
	if (!command || ["help","-h","--help"].includes(command)) return console.log(help);
	if (command === "--version" || command === "-v")
		return console.log(JSON.parse(readFileSync(new URL("../package.json",import.meta.url))).version);
	const root = realpathSync(process.cwd());
	if (command === "skills") return withDistribution(source =>
		console.log(catalog(readFileSync(join(source,"templates/files.txt"), "utf8").split("\n")).join("\n")));
	if (command === "create") {
		const {values,positionals} = parseArgs({args, allowPositionals:true, options:{
			"no-install":{type:"boolean"}, "no-engine":{type:"boolean"},
			...Object.fromEntries(["out","template","skills","config","design-md","design-bundle","brief","reference"].map(key=>[key,{type:"string"}])),
		}});
		const {template = "react-rust", skills, config, out} = values;
		const empty = template === "none";
		const engine = !values["no-engine"];
		if ((!empty && template !== "react-rust") || positionals.length !== (config ? 0 : 1) ||
			(empty && ["config","design-md","design-bundle","brief","reference"].some(key=>key in values))) throw Error(help);
		return withDistribution(async source => {
			const {loadProfile,plan} = await import(pathToFileURL(join(source,".agents/scripts/profile.mjs")));
			const name = config ? loadProfile(config).result.product : plan({product:positionals[0],platforms:{web:true}}).product;
			const dest = resolve(root,out ?? name);
			const options = config ? ["--config",config] : [name];
			for (const key of ["out","design-md","design-bundle","brief","reference"]) if (key in values) options.push("--"+key,values[key]);
			if (!engine || empty) {
				if (empty && !engine && skills === "none") throw Error("Select at least one component");
				const paths = readFileSync(join(source,"templates/files.txt"),"utf8").split("\n");
				resolveSkills(catalog(paths), skills);
			}
			if (empty) mkdirSync(dest);
			else {
				if (!engine) options.push("--no-engine");
				else if (skills !== undefined) options.push("--skills",skills);
				run(process.execPath,[join(source,"scripts/broccoli.mjs"),"create",...options],root);
			}
			if (empty || (!engine && skills !== "none")) {
				const {parseAdoption} = await import(pathToFileURL(join(source,".agents/scripts/adopted.mjs")));
				await manage(source,dest,"init",{profile:"recommended",agents:detect(dest).agents,skills,engine,parseAdoption,
					validate:()=>run(process.execPath,[join(source,".agents/scripts/workflow.mjs"),"check"],dest)});
			}
			if (!empty && !values["no-install"]) {
				try { run("pnpm",["run","setup"],dest); }
				catch (err) { throw Error(err.message + ". Project retained at " + dest + ". Install prerequisites and retry pnpm run setup there."); }
				console.log("Setup complete · cd " + dest + " and run pnpm api and pnpm dev in separate terminals.");
			}
		});
	}
	const flags = {
		init:["design-bundle","skills","no-engine","yes","agents","profile","checks","dry-run"], update:["dry-run","skills","engine","no-engine","resume-workflows"], doctor:["fix"],
		uninstall:["yes","dry-run"], dashboard:["port"],
	};
	if (!Object.hasOwn(flags,command)) throw Error(help);
	const {values} = parseArgs({args,options:Object.fromEntries(flags[command].map(name=>
		[name,{type:["design-bundle","skills","agents","profile","port","checks"].includes(name)?"string":"boolean",...(name==="yes"?{short:"y"}:{})}]))});
	if (values.engine && values["no-engine"]) throw Error("Choose either --engine or --no-engine");
	const dryRun = Boolean(values["dry-run"]);
	if (command === "uninstall" && !dryRun && !values.yes)
		throw Error("Preview with broccoli uninstall --dry-run, then confirm with broccoli uninstall --yes");
	if (command === "dashboard") {
		const port = Number(values.port ?? 4317);
		if (!Number.isInteger(port) || port<0 || port>65535) throw Error("Invalid port");
		if (!installed(root) && !existsSync(join(root,".agents/managed.json")) && !existsSync(join(root,"templates/files.txt"))) throw Error("Run broccoli init first");
		return withDistribution(async source => {
			const installation = installed(root);
			if (installation?.data.engine === false) throw Error("Dashboard requires the workflow engine");
			if (installation) prepareRuntime(source,installation.data);
			const {dashboard} = await import(pathToFileURL(join(source,".agents/scripts/dashboard.mjs")));
			const server = dashboard();
			await new Promise((done,fail)=>{
				server.once("error",fail);
				server.once("close",done);
				server.listen(port,"127.0.0.1",()=>console.log("Broccoli · http://127.0.0.1:" + server.address().port));
				for (const signal of ["SIGINT","SIGTERM"]) process.once(signal,()=>server.close());
			});
		});
	}
	const options = command !== "init" ? {} : values["no-engine"] ?
		{profile:"recommended",agents:["codex"]} : await choose(detect(root),values,dryRun);
	await withDistribution(async source => {
		const {parseAdoption} = await import(pathToFileURL(join(source,".agents/scripts/adopted.mjs")));
		const validate = () => run(process.execPath,[join(source,".agents/scripts/workflow.mjs"),"check"],root);
		const {designBundle} = await import(pathToFileURL(join(source,".agents/scripts/design-bundle.mjs")));
		options.designSources = designBundle(values["design-bundle"]);
		await manage(source,root,values.fix ? "update" : command,{...options,skills:values.skills,engine:values["no-engine"] ? false : values.engine,dryRun,parseAdoption,validate,repair:values.fix,resume:values["resume-workflows"]});
		if (command === "doctor" || (command === "init" && !dryRun)) {
			if (installed(root)?.data.engine === false) return;
			const missing = dependencies(root);
			if (values.fix && missing.includes("graphify")) run("uv",["tool","install","graphifyy==0.8.25"],root);
			if (command === "doctor") {
				const installation = installed(root);
				if (installation) prepareRuntime(source,installation.data);
				validate();
			}
		}
	});
}

main(process.argv.slice(2)).catch(error=>{ console.error("Broccoli · " + error.message); process.exitCode=1; });
