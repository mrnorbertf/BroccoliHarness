import { createHash, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { delimiter, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { ensure } from "./tasks.mjs";
import { markdownProse, scenarioTitles } from "./scenario-evidence.mjs";

const names = ["proposal", "design", "ux"];
const digest = value => createHash("sha256").update(value).digest("hex");
const stat = path => lstatSync(path,{throwIfNoEntry:false});
function identity(id) {
	ensure(typeof id === "string" && /^[a-z][a-z0-9-]*$/.test(id),"Invalid change ID");
	return "changes/" + id;
}

function directory(root, path, create = false) {
	let current = root;
	for (const segment of path.split("/")) {
		current = join(current,segment);
		if (!stat(current)) {
			if (!create) return;
			mkdirSync(current,{recursive:true});
		}
		ensure(stat(current).isDirectory(), "Unsafe directory: " + path);
	}
	return current;
}

export function documentPaths(root,id) {
	const prefix = identity(id);
	const folder = directory(root,prefix);
	if (!folder) return [];
	const entries = readdirSync(folder);
	ensure(entries.length && entries.every(name=>names.some(key=>name===key+".md")),
		"Expected only proposal.md, design.md and optional ux.md in " + prefix);
	return names.filter(key=>entries.includes(key+".md")).map(key=>{
		const path = prefix+"/"+key+".md";
		const info = stat(join(root,path));
		ensure(info?.isFile() && info.nlink===1 && info.size<=262144, "Unsafe or oversized document: "+path);
		return path;
	});
}

// Use the installed Graphify library in isolated Python. No repository imports,
// semantic inference, repository scan or provider calls. Only metadata crosses stdin.
const builder = `
import json, sys, tempfile
import networkx as nx
from pathlib import Path
from importlib.metadata import version
from graphify.build import build_from_json
from graphify.export import to_json
data=json.load(sys.stdin)
g=build_from_json(data, directed=True)
if set(g.nodes) != {n["id"] for n in data["nodes"]} or set(g.edges) != {(e["source"], e["target"]) for e in data["edges"]}:
    raise ValueError("Graphify dropped or merged an artifact link")
for source in g.nodes:
    if source == "change": continue
    if not nx.has_path(g, source, "change"):
        raise ValueError("Disconnected artifact: "+source)
with tempfile.TemporaryDirectory() as folder:
    file=Path(folder)/"graph.json"
    to_json(g, {0:list(g.nodes)}, str(file))
    output=json.loads(file.read_text())
    output["graph"]["graphify"]=version("graphifyy")
    print(json.dumps(output))
`;

function python() {
	const configured = process.env.GRAPHIFY_PYTHON;
	if (configured) {
		ensure(isAbsolute(configured),"GRAPHIFY_PYTHON must be absolute");
		return configured;
	}
	for (const dir of (process.env.PATH ?? "").split(delimiter)) {
		if (!isAbsolute(dir) || dir.split(sep).includes("node_modules")) continue;
		const cli = join(dir,"graphify");
		if (!stat(cli)) continue;
		const path = join(dirname(realpathSync(cli)), "python");
		if (stat(path)) return path;
	}
	throw new Error("Graphify required. Install uv tool install graphifyy==0.8.25 or set GRAPHIFY_PYTHON");
}

function checkBuilder() {
	const run = spawnSync(python(),["-I","-c",
		"from graphify.build import build_from_json; from graphify.export import to_json; from importlib.metadata import version; print(version('graphifyy'))"],
		{encoding:"utf8",timeout:15000});
	ensure(run.status===0 && run.stdout.trim()==="0.8.25","Install graphifyy==0.8.25 and check GRAPHIFY_PYTHON");
}

function graphify(root,id,data,report=false) {
	const run = spawnSync(python(),["-I","-c",builder],{
		encoding:"utf8",input:JSON.stringify(data),timeout:30000,maxBuffer:4*1024*1024,
	});
	ensure(run.status===0,"Graphify failed. Check GRAPHIFY_PYTHON and graphifyy installation. "+
		(run.error?.message ?? run.stderr?.slice(-500) ?? ""));
	const graph = JSON.parse(run.stdout);
	ensure(graph.graph?.graphify==="0.8.25","Install the supported graphifyy==0.8.25");
	const links = graph.links ?? graph.edges;
	ensure(graph.directed && graph.nodes.length===data.nodes.length && links.length===data.edges.length &&
		data.edges.every(edge=>links.some(link=>link.source===edge.source && link.target===edge.target)),
		"Graphify export does not match artifact links");
	const out = report ? ".work/reports/"+id : "graphify-out/"+identity(id);
	const file = report ? "graph-"+digest(JSON.stringify(data)).slice(0,16)+".json" : "graph.json";
	const dir = directory(root,out,true);
	const tmp = join(dir,randomUUID()+".tmp");
	try {
		writeFileSync(tmp,JSON.stringify(graph,null,2)+"\n",{flag:"wx",mode:0o600});
		renameSync(tmp,join(dir,file));
	} finally { rmSync(tmp,{force:true}); }
	return {path:out+"/"+file,version:graph.graph.graphify,digest:digest(JSON.stringify(data)),
		nodes:graph.nodes.length,links:links.length};
}

function extraction(root,id,{proposalOnly=false,ui=false}={}) {
	const prefix = identity(id);
	const paths = documentPaths(root,id);
	const nodes = [{id:"change",label:id,file_type:"document",source_file:prefix+"/proposal.md"}];
	const edges = [];
	const hashes = {};
	const edge = (source,target,relation,file) => {
		if (!edges.some(e=>e.source===source && e.target===target))
			edges.push({source,target,relation,source_file:file,confidence:"EXTRACTED"});
	};
	for (const name of names) {
		const file = prefix+"/"+name+".md";
		const present = paths.includes(file);
		if (name!=="proposal" && (proposalOnly || (name==="ux" && !ui && !present))) continue;
		ensure(present,"Missing "+file);
		const body = readFileSync(join(root,file),"utf8");
		const text = markdownProse(body).replace(/`[^`\n]*`/g,"code");
		ensure(!body.includes("{{fill}}") && text.replace(/^#.*$/gm,"").replace(/\[[^\]]*\]\([^)]+\)/g,"").trim(),
			"Complete the document: "+file);
		hashes[name] = digest(body);
		nodes.push({id:name,label:id+" "+name,file_type:"document",source_file:file,digest:hashes[name]});
		if (name==="proposal") {
			for (const heading of ["Goal","Why","Approach"]) {
				const sections = text.split(/^##\s+/m).slice(1).filter(s=>s.split("\n")[0].trim()===heading);
				ensure(sections.length===1 && sections[0].split("\n").slice(1).join("\n").split(/^#/m)[0].trim(),
					"Expected one nonempty ## "+heading+" in "+file);
			}
			edge("proposal","change","defines",file);
			for (const title of scenarioTitles(body,id)) {
				const key = "scenario_"+digest(title).slice(0,16);
				nodes.push({id:key,label:title,file_type:"document",source_file:file});
				edge(key,"proposal","acceptance_for",file);
			}
		}
		const targets = new Set();
		for (const [,url] of text.matchAll(/(?<!!)(?<!\\)\[[^\]\n]+\]\(([^)\s]+)\)/g)) {
			if (/^(?:https?:|mailto:|#)/i.test(url)) continue;
			const path = relative(root,resolve(root,prefix,url.split("#")[0])).split(sep).join("/");
			ensure(!path.startsWith("../") && !isAbsolute(url) && !path.split("/").some(part=>part.startsWith(".") && ![".agents",".broccoli",".codex"].includes(part)),
				"Unsafe link in "+file);
			const info = directory(root,path.split("/").slice(0,-1).join("/")) && stat(join(root,path));
			ensure(info?.isFile() && info.nlink===1,"Broken link "+url+" in "+file);
			if (paths.includes(path)) {
				const target = path.split("/").pop().slice(0,-3);
				targets.add(target);
				if (!proposalOnly && target!==name) edge(name,target,"references",file);
			} else {
				const key = "source_"+digest(path).slice(0,16);
				if (!nodes.some(n=>n.id===key)) nodes.push({id:key,label:path,file_type:"document",source_file:path});
				edge(key,name,"referenced_by",file);
			}
		}
		if (name!=="proposal") ensure(targets.has("proposal"),file+" must link to proposal.md");
		if (name==="ux") ensure(targets.has("design"),file+" must link to design.md");
	}
	return {hashes,data:{nodes,edges}};
}

export function validateChange(root,id,options) {
	const {hashes,data}=extraction(root,id,options);
	return {hashes,graph:graphify(root,id,data)};
}

// Keep the evidence graph in the initiating checkout after the task tree is removed.
// User notes, raw results, prompts and screenshots are never exported.
export function evidenceGraph(root,state,actor,revision) {
	const id = state.change;
	identity(id);
	const source_file = ".work/reports/"+id+"/report.md";
	const data = state.documents ? extraction(root,id,{ui:state.scope?.includes("ui")}).data :
		{nodes:[{id:"change",label:id,file_type:"document",source_file}],edges:[]};
	if (state.documents) ensure(state.documents.graph.digest===digest(JSON.stringify(data)),"Changed artifact inputs");
	const add = (key,label,target,relation) => {
		data.nodes.push({id:key,label,file_type:"document",source_file});
		data.edges.push({source:key,target,relation,source_file,confidence:"EXTRACTED"});
	};
	add("revision",revision,"change","candidate_for");
	for (const [i,row] of (actor.scenarios ?? []).entries()) {
		const key = "evidence_"+i;
		const target = row.name ? "scenario_"+digest(row.name).slice(0,16) : "change";
		add(key,row.status+" "+(row.test ?? "observation "+(i+1)),target,"verifies");
		data.edges.push({source:key,target:"revision",relation:"observed_on",source_file,confidence:"EXTRACTED"});
	}
	return graphify(process.cwd(),id,data,true);
}

export function approveDocuments(root,state) {
	const {change:id,stage,scope=[],route} = state;
	if (route==="research" || !["requirements","design","implement","verify","deliver"].includes(stage)) return;
	const required = scope.includes("ui") || state.size==="large" || state.adaptive?.effective?.size==="large" || state.adaptive?.risk==="high";
	if (!required && !state.documents && !directory(root,identity(id))) {
		if (stage==="verify") checkBuilder();
		return;
	}
	const accepted = validateChange(root,id,{proposalOnly:stage==="requirements",ui:scope.includes("ui")});
	if (stage!=="requirements" && state.documents) {
		for (const [name,hash] of Object.entries(state.documents.hashes)) {
			if (stage==="design" && (name!=="proposal" || route!=="feature")) continue;
			ensure(accepted.hashes[name]===hash,"Changed "+name+".md. Return to "+
				(name==="proposal" && route==="feature" ? "requirements" : "design")+" with workflow back");
		}
		if (stage!=="design") ensure(accepted.graph.digest===state.documents.graph.digest,"Document set changed. Return to design");
	}
	state.documents=accepted;
	return accepted.graph;
}

function init(root,id,ui) {
	const folder = identity(id);
	ensure(!directory(root,folder),"Change already exists: "+folder);
	const parent = directory(root,"changes",true);
	const dir = join(parent,id);
	mkdirSync(dir);
	const write = (name,body)=>writeFileSync(join(dir,name+".md"),body,{flag:"wx"});
	write("proposal","# "+id+"\n\n## Goal\n\n{{fill}}\n\n## Why\n\n{{fill}}\n\n## Approach\n\n{{fill}}\n");
	write("design","# Technical design\n\n[Proposal](proposal.md)\n\n{{fill}}\n");
	if (ui) write("ux","# UX and UI\n\n[Proposal](proposal.md) · [Design](design.md)\n\n{{fill}}\n");
	console.log(folder);
}

if (import.meta.main) {
	try {
		const [action,id,flag,...extra] = process.argv.slice(2);
		const root = process.cwd();
		ensure(!extra.length && (!flag || (action==="init" && flag==="--ui")), "Unexpected artifact arguments");
		if (action==="init") init(root,id,flag==="--ui");
		else {
			ensure((action==="graph" && id) || (action==="validate" && !id),"Use init ID [--ui], graph ID or validate");
			const entries = id ? [id] : directory(root,"changes") ? readdirSync(join(root,"changes")).sort() : [];
			if (!entries.length) checkBuilder();
			for (const change of entries) console.log(change,JSON.stringify(validateChange(root,change).graph));
			console.log("Validated changes:",entries.length);
		}
	} catch (error) { console.error(error.message); process.exitCode=1; }
}
