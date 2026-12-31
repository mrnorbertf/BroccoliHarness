import { selectSkills } from "./components.mjs";
import { createHash } from "node:crypto";
import { lstatSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { apply, checkIdle, local, manifestPath, planHistoryMigration, previous, upgrade } from "./upgrade.mjs";

const inventory = ".broccoli/install.json";
const adapter = ".broccoli/adoption.json";
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const serialize = value => JSON.stringify(value, null, 2) + "\n";
const exists = (root, file) => Boolean(lstatSync(join(root, file), { throwIfNoEntry: false }));
const read = (root, file) => local(root, file)?.toString();
const integrations = {
	codex: "AGENTS.md", claude: "CLAUDE.md", cursor: ".cursor/rules/broccoli.mdc", other: "AGENTS.md",
};
export const profiles = ["recommended", "minimal", "custom"];
export const agents = Object.keys(integrations);

export function detect(root) {
	const has = path => exists(root, path);
	const pkg = JSON.parse(read(root, "package.json") ?? "{}");
	const scripts = pkg.scripts ?? {};
	const deps = { ...pkg.dependencies, ...pkg.devDependencies };
	const python = ["pyproject.toml", "requirements.txt", "setup.py", "pytest.ini"].some(has);
	const rust = has("Cargo.toml");
	const locks = { npm:"package-lock.json", pnpm:"pnpm-lock.yaml", yarn:"yarn.lock", bun:"bun.lock" };
	const pinned = pkg.packageManager?.split("@")[0];
	const manager = has("package.json") ? pinned ?? Object.keys(locks).find(k => has(locks[k])) ??
		(has("bun.lockb") ? "bun" : "npm") : python ? "python" : rust ? "cargo" : "none";
	if (!Object.hasOwn(locks, manager) && !["python","cargo","none"].includes(manager))
		throw Error("Unsupported package manager " + manager);
	let checks = [];
	if (Object.hasOwn(locks, manager)) {
		const names = scripts["check:ci"] ? ["check:ci"] : ["lint","typecheck","test","build"];
		checks = names.filter(key => typeof scripts[key] === "string" && scripts[key].trim() &&
			!scripts[key].includes("no test specified")).map(key => [manager, "run", key]);
	} else if (manager === "python") {
		const pytest = has("pytest.ini") || ["pyproject.toml","requirements.txt"].some(f=>read(root,f)?.includes("pytest"));
		if (pytest || has("tests") || readdirSync(root).some(name => /^test.*\.py$/.test(name)))
			checks = [pytest ? ["python3","-m","pytest"] : ["python3","-m","unittest","discover",...(has("tests") ? ["-s","tests"] : [])]];
	} else if (manager === "cargo") checks = [["cargo","test"]];
	const stack = [has("package.json") && "Node", python && "Python", rust && "Rust",
		...["react","react-native","next","typescript","vite","vue","svelte"].filter(key=>deps[key]),
		has(".github/workflows") && "GitHub Actions", has("openspec") && "OpenSpec"].filter(Boolean);
	const detected = agents.filter(key => key !== "other" && has(key === "cursor" ? ".cursor" : integrations[key]));
	return { manager, checks, stack, agents: detected.length ? detected : ["codex"] };
}

function settings(options) {
	if (!profiles.includes(options?.profile) || !Array.isArray(options.agents) || !options.agents.length ||
		!options.agents.every(key => agents.includes(key))) throw Error("Select a valid profile and at least one agent");
	if (options.engine === false && options.skills === "none") throw Error("Select at least one component");
	return { profile: options.profile, agents: [...new Set(options.agents)], engine: options.engine, skills: options.skills };
}

// Only files owned by the installer are candidates for replacement or removal.
// Application configuration, roadmap entries, check definitions and task history stay local.
function payload(source, config, roadmap) {
	const {profile, agents} = config;
	const files = new Map([[".agents/VERSION", JSON.parse(read(source,"package.json")).version + "\n"]]);
	const nativeRoles = agents.includes("codex");
	for (const path of read(source,"templates/files.txt").trim().split("\n")) {
		if (!path.startsWith(".agents/") && !path.startsWith(".codex/agents/") &&
			!(profile !== "minimal" && path.startsWith("docs/") && path !== "docs/project-profile.md")) continue;
		const dest = path.startsWith("docs/") ? ".broccoli/" + path :
			nativeRoles ? path : path.replace(".codex/agents/", ".agents/roles/");
		let body = read(source, path);
		if (path.startsWith(".agents/skills/") && local(source,path.split("/").slice(0,3).join("/")+"/manifest.json")) {
			files.set(dest,body);
			continue;
		}
		if (path.endsWith(".toml") || path === ".agents/CONTEXT.md") body = body
			.replace("Rust domain logic", "Domain logic")
			.replace("Axum, Tower, OpenAPI, and Rust route tests", "API contracts and route tests")
			.replace("TypeScript, React, performance", "Client code, performance")
			.replace("Rust operation, Axum adapter, Utoipa owner", "operation, adapter, schema owner")
			.replace("Axum, OpenAPI, TypeScript", "API, schema, client")
			.replace("Rust serialization, Axum routes, Utoipa schema, openapi.json, TypeScript validation", "serialization, routes, schema, client validation")
			.replace("React action, TypeScript call, Axum route, Rust operation", "user action, client call, route, operation")
			.replace("Rust, Axum, TypeScript, and React changes", "project changes")
			.replace(/For API follow broccoli-module .*?Tailwind tokens\./, "Trace the API from implementation through schema and client validation. Follow the project's components and tokens.");
		if (!nativeRoles) body = body.replaceAll(".codex/agents", ".agents/roles")
			.replaceAll(String.raw`.codex\/agents`, String.raw`.agents\/roles`);
		if (path.startsWith(".agents/scripts/")) {
			body = body.replace(/from "(yaml|smol-toml)"/g, 'from "../runtime/$1.mjs"');
			if (path.endsWith("/roadmap.mjs")) body = body.replace('const file = "ROADMAP.md";', 'const file = "' + roadmap + '";');
			if (path.endsWith("/dashboard.mjs")) body = body.replace('"ROADMAP.md"', JSON.stringify(roadmap));
			if (path.endsWith("/workflow.mjs")) body = body.replace('path !== "ROADMAP.md"', 'path !== "' + roadmap + '"');
		}
		if (/\.(md|toml|mjs)$/.test(path)) body = body
			.replaceAll("pnpm feedback ", "node .agents/scripts/feedback.mjs ")
			.replaceAll("pnpm preflight", "node .agents/scripts/preflight.mjs")
			.replaceAll("pnpm workflow", "node .agents/scripts/workflow.mjs")
			.replaceAll("pnpm roadmap", "node .agents/scripts/roadmap.mjs")
			.replaceAll("pnpm artifacts:validate", "node .agents/scripts/artifacts.mjs validate")
			.replaceAll("pnpm artifacts ", "node .agents/scripts/artifacts.mjs ");
		if (path.endsWith(".md")) body = body.replaceAll("ROADMAP.md",roadmap)
			.replace(/(\]\((?:\.\.\/)*)docs\//g, "$1.broccoli/docs/");
		files.set(dest, body);
	}
	for (const name of readdirSync(join(source, ".agents/runtime"), { recursive:true })) {
		const path = ".agents/runtime/" + name;
		if (lstatSync(join(source,path)).isFile()) {
			// Common application .gitignore rules exclude every dist/ directory.
			const data = local(source,path);
			files.set(path.replace("/dist/", "/lib/"), name.endsWith(".mjs") ?
				data.toString().replaceAll("/dist/", "/lib/") : data);
		}
	}
	selectSkills(files, config.skills, config.engine);
	return files;
}

// This root is a newly extracted, trusted distribution. Never import a
// project's scripts into the installer process to validate its contents.
export function prepareRuntime(source, config) {
	for (const [path,body] of payload(source,config,config.roadmap)) {
		if (path.startsWith(".agents/scripts/")) writeFileSync(join(source,path),body);
	}
}

const begin = "<!-- broccoli:start -->";
const end = "<!-- broccoli:end -->";
function guidance(roadmap, profile) {
	return [begin, "## Broccoli workflow", "",
		"Keep this project's rules and use the Broccoli workflow for changes. Start from .agents/CONTEXT.md.",
		"Use " + roadmap + " for task tracking. Run node .agents/scripts/roadmap.mjs next.",
		'Preview with node .agents/scripts/plan.mjs "Goal". Start with node .agents/scripts/workflow.mjs start ID adaptive "Goal".',
		"Before the installation commit, add --worktree off to start in a repository with an existing commit. Use isolated worktrees after committing setup.",
		"Use node .agents/scripts/workflow.mjs for all workflow commands. This project uses .broccoli/adoption.json for checks.",
		"Apply all routed UI skills and review actual narrow and wide renders, keyboard interaction, failure, recovery and outcomes.",
		...(profile === "minimal" ? [] : ["See .broccoli/docs/ui-review.md and .broccoli/docs/artifacts.md."]),
		"Respect the existing toolchain and permission boundaries. Do not start paid or remote operations without permission.", end].join("\n");
}

function save(root, changes, action, dryRun, validate, migration) {
	if (exists(root, ".broccoli-upgrade")) throw Error("Resolve interrupted upgrade in .broccoli-upgrade first");
	if (changes.length && !dryRun) apply(root, changes, validate, migration);
	console.log((dryRun ? "Preview " : "") + action + " · " + changes.length + " changes");
	if (dryRun) for (const item of changes) console.log(item.path);
}

export function installed(root) {
	const raw = local(root,inventory);
	if (!raw) return;
	const data = JSON.parse(raw);
	if (data.format !== 1 || !/^\d+\.\d+\.\d+$/.test(data.version) ||
		!["ROADMAP.md",".broccoli/ROADMAP.md"].includes(data.roadmap) || !data.files || !data.blocks)
		throw Error("Invalid installation inventory");
	settings(data);
	return {data,raw};
}

export async function manage(source, root, action, options) {
	const version = JSON.parse(read(source,"package.json")).version;
	const prior = installed(root);
	const generated = local(root,manifestPath);
	const imports = [];
	for (const [path,body] of options.designSources ?? []) {
		const before = local(root,path);
		if (before && !before.equals(Buffer.from(body))) conflict(path);
		if (!before) imports.push({path,old:before,body});
	}
	if (generated && prior) throw Error("Conflicting Broccoli inventories");
	if (generated) {
		if (options.engine === false) throw Error("Generated applications use workflow scripts. Use create --no-engine for a standalone starter.");
		if (action === "update") return upgrade(source,version,root,options.dryRun,options.skills,options.resume);
		const state = previous(root,version,generated);
		const changes = Object.entries(state.files).map(([path,hash]) => {
			const old = local(root,path);
			if (!old || digest(old)!==hash) throw Error("Managed file conflict: " + path);
			return {path,old};
		});
		if (action === "uninstall") {
			checkIdle(root);
			save(root,[...changes,{path:manifestPath,old:generated}],"Remove generated workflow files",options.dryRun);
			console.log("Application sources, scripts, CI and project notes retained. Review references to removed workflow files.");
		} else {
			if (options.designSources?.size) save(root,imports,"Import design sources",options.dryRun);
			console.log("Generated project · Broccoli " + state.version);
		}
		return;
	}
	if (!prior && action !== "init") throw Error("Broccoli is not installed. Run broccoli init");
	const old = prior?.data;
	const hadEngine = old && old.engine !== false;
	const config = settings(old ? {...old, engine: options.engine ?? old.engine, skills: options.skills ?? old.skills} : options);
	const engine = config.engine !== false;
	const roadmap = old?.roadmap ?? (local(root,"ROADMAP.md") ? ".broccoli/ROADMAP.md" : "ROADMAP.md");
	const removing = action === "uninstall";
	const files = payload(source,config,roadmap);
	const migration = action === "update"
		? await planHistoryMigration(source, root, hadEngine && engine ? old.version : undefined, version, options.resume)
		: undefined;
	const changes = [], hashes = {}, blocks = {};
	const conflict = path => { throw Error("Managed file conflict. No files written: " + path); };
	const queue = (path, before, body) => {
		if (body === undefined ? before !== undefined : !before?.equals(Buffer.from(body)))
			changes.push({path, old:before, body});
	};
	if (!prior) changes.push(...imports);
	if (old) {
		if (version.localeCompare(old.version, "en", {numeric:true}) < 0 && action === "update") throw Error("Refusing downgrade");
		for (const [path,hash] of Object.entries(old.files)) {
			if (!/^(?:\.agents\/|\.codex\/agents\/|\.broccoli\/docs\/)[\w./-]+$/.test(path) ||
				path.split("/").some(part=>!part || part===".." || part===".")) throw Error("Unsafe inventory path");
			const before = local(root,path);
			if (!before && options.repair && files.has(path) && digest(files.get(path)) === hash) continue;
			if (!before || digest(before)!==hash) conflict(path);
			if (removing || !files.has(path)) queue(path,before);
		}
	}
	if (!removing) for (const [path,body] of files) {
		const before = local(root,path);
		if (before && !Object.hasOwn(old?.files ?? {},path)) {
			if (before.equals(Buffer.from(body))) continue;
			conflict(path);
		}
		hashes[path] = digest(body);
		queue(path,before,body);
	}
	if (engine || hadEngine) for (const path of new Set(config.agents.map(key=>integrations[key]).concat(".gitignore"))) {
		const before = local(root,path);
		const text = before?.toString() ?? "";
		if (before && !before.equals(Buffer.from(text))) conflict(path);
		const ignore = path === ".gitignore";
		const marker = ignore ? "# broccoli:start" : begin;
		const close = ignore ? "# broccoli:end" : end;
		const block = ignore ? [marker,"/.work/","/.broccoli-upgrade/","/graphify-out/",close].join("\n") : guidance(roadmap,config.profile);
		const last = old?.blocks[path];
		let prefix = text, suffix = "";
		if (last) {
			const start = text.indexOf(marker), finish = text.indexOf(close) + close.length;
			if (start < 0 || start !== text.lastIndexOf(marker) || digest(text.slice(start,finish)) !== last.hash) conflict(path);
			prefix = text.slice(0,start);
			suffix = text.slice(finish);
			if (suffix.startsWith("\n")) suffix = suffix.slice(1);
			if (last.separator && prefix.endsWith("\n")) prefix = prefix.slice(0,-1);
		} else if (hadEngine || text.includes(marker) || text.includes(close)) conflict(path);
		const separator = prefix.length>0 && !prefix.endsWith("\n");
		const created = last?.created ?? !before;
		if (path === integrations.cursor && created && !before)
			prefix = "---\nalwaysApply: true\n---\n";
		if (engine) blocks[path] = {hash:digest(block),separator,created};
		const remaining = path === integrations.cursor && created && prefix === "---\nalwaysApply: true\n---\n" && !suffix ?
			"" : prefix + (separator && suffix ? "\n" : "") + suffix;
		queue(path,before,removing || !engine ? (created && !remaining ? undefined : remaining) :
			prefix+(separator ? "\n" : "")+block+"\n"+suffix);
	}
	const info = engine ? detect(root) : {manager:"none",checks:[]};
	if (options.checks && !old) {
		const scripts = JSON.parse(read(root,"package.json") ?? "{}").scripts ?? {};
		info.checks = options.checks.map(key => {
			if (!Object.hasOwn(scripts,key) || !scripts[key]?.trim()) throw Error("Unknown check script " + key);
			return [info.manager,"run",key];
		});
	}
	const seeds = new Map([[roadmap,"# Broccoli roadmap\n\n## Now\n\n## Next\n\n## Later\n\n## Ideas\n\n## Done\n"],
		[adapter,serialize({version:1,manager:info.manager,checks:info.checks})]]);
	const seeded = {};
	if (engine || hadEngine) for (const [path,body] of seeds) {
		const before = local(root,path);
		if (!old && before) conflict(path);
		if (removing || !engine) {
			if (before && digest(before) === old.seeded?.[path]) queue(path,before);
		} else {
			if (hadEngine && !before) conflict(path);
			if (before && !Object.hasOwn(old?.seeded ?? {}, path)) continue;
			seeded[path] = old?.seeded?.[path] ?? digest(body);
			if (!before) queue(path,before,body);
		}
	}
	if (engine && !removing) {
		const configured = options.parseAdoption(read(root,adapter) ?? seeds.get(adapter));
		if (configured.version !== 1 || !Array.isArray(configured.checks)) throw Error("Invalid " + adapter);
		info.checks = configured.checks;
	}
	if (migration?.change) changes.unshift(migration.change);
	queue(inventory,prior?.raw,removing ? undefined : serialize({format:1,version,...config,roadmap,files:hashes,blocks,seeded}));
	if (action === "doctor" || (old && action === "init")) {
		if (changes.length) throw Error("Installed version differs. Run broccoli update");
		if (options.designSources?.size) save(root,imports,"Import design sources",options.dryRun);
		console.log("Installation intact · Broccoli " + old.version);
	} else save(root,changes,action,options.dryRun,removing || !engine ? undefined : () => {
		prepareRuntime(source,{...config,roadmap});
		options.validate();
	}, migration);
	if (!removing) {
		console.log("Workflow · " + (engine ? "enabled" : "disabled") + " · Skills · " + (config.skills ?? "recommended"));
		if (!engine) return;
		console.log("Agents · " + config.agents.join(", ") + " · " + config.profile);
		console.log("Checks · " + (info.checks.map(args=>args.join(" ")).join(", ") || "none detected. Configure .broccoli/adoption.json before verification."));
		console.log("Next · node .agents/scripts/roadmap.mjs next");
	}
}
