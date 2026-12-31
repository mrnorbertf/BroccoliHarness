import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { existsSync, lstatSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { readAdoption } from "./adopted.mjs";

const command = (name, file, ...args) => ({ name, file, args });
const pnpm = (name, ...args) => command(name, "pnpm", ...args);
const cargo = (name, ...args) => command(name, "cargo", ...args);
const node = (name, ...args) => command(name, process.execPath, ...args);

const withReporter = (testRunner, step) => ({ ...step, testRunner });
const artifacts = pnpm("Artifacts", "artifacts:validate");
// Upgrades preserve the consumer package.json. Run the new managed validator
// directly until the consumer has added the package script.
const managedArtifacts = node("Artifacts", ".agents/scripts/artifacts.mjs", "validate");
const artifactGate = pkg => pkg?.scripts?.["spec:validate"] && !pkg.scripts["artifacts:validate"]
	? managedArtifacts : artifacts;
const roadmap = pnpm("Roadmap", "roadmap", "check");
const productChecks = [
	[pnpm("Product profile", "plan")],
	[pnpm("Workflow rules", "workflow", "check")],
];
const rustFormat = cargo("Rust format", "fmt", "--all", "--", "--check");
const rust = [
	[rustFormat],
	[
		cargo("Rust Clippy", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
		withReporter("cargo", cargo("Rust tests", "test", "--workspace", "--locked")),
	],
];
const web = withReporter("vitest", pnpm("Web checks", "--filter", "web", "check"));
const dashboard = pnpm("Dashboard build", "dashboard:build");
const webBuild = pnpm("Web build", "--filter", "web", "build");
const apiBuild = cargo("API build", "build", "--locked");
const playwright = withReporter("playwright", pnpm("Playwright", "exec", "playwright", "test"));
const bootstrap = node("Generated project and browser", "tests/bootstrap.mjs");
const nativeTests = {
	...cargo("Rust tests", "test", "--locked", "--manifest-path", ".agents/cli/Cargo.toml",
		"--target-dir", "target/broccoli-cli"),
	testRunner: "cargo", requireCargoTests: true,
};
const harnessTests = withReporter("node", node("Harness tests", "--test", "tests/*.test.mjs"));
const workspace = [[withReporter("workspace", pnpm("Workspace tests", "workspace:test"))],
	[pnpm("Workspace build", "workspace:build")]];

function filesFrom(value) {
	const files = value === undefined ? [] : JSON.parse(value);
	if (!Array.isArray(files) || files.some(file =>
		typeof file !== "string" || !file || isAbsolute(file) || file.includes("\0") ||
		file.split(/[\\/]/).includes("..")))
		throw new Error("Expected relative verification file paths");
	return [...new Set(files)];
}

function inside(cwd, path) {
	const name = relative(cwd, realpathSync(path));
	return name !== ".." && !name.startsWith(".." + sep) && !isAbsolute(name);
}

function documentation(cwd) {
	const files = ["README.md", "ROADMAP.md", "CHANGELOG.md"];
	function collect(dir) {
		for (const entry of readdirSync(resolve(cwd, dir), { withFileTypes: true })) {
			const file = dir + "/" + entry.name;
			if (entry.isDirectory()) collect(file);
			else if (entry.isFile() && file.endsWith(".md")) files.push(file);
		}
	}
	for (const dir of ["docs", "changes"])
		if (existsSync(resolve(cwd, dir)) && inside(cwd, resolve(cwd, dir))) collect(dir);
	return files.filter(file => existsSync(resolve(cwd, file)));
}

function packagedSkillLink(cwd, file, source, target) {
	const entry = /^\.agents\/skills\/(broccoli-[a-z0-9-]+)\/(.+)$/.exec(file);
	if (!entry || entry[2] === "BROCCOLI.md") return false;
	const [, id, relative] = entry;
	const directory = resolve(cwd, ".agents/skills", id);
	const manifestPath = join(directory, "manifest.json");
	if (!existsSync(manifestPath)) return false;
	// Standalone focused candidates without packaged skill links do not need YAML.
	const load = createRequire(import.meta.url);
	const { parse } = load(existsSync(new URL("../runtime/yaml.mjs", import.meta.url)) ? "../runtime/yaml.mjs" : "yaml");
	const registry = parse(readFileSync(resolve(cwd, ".agents/skill-sources.yaml"), "utf8"));
	const record = registry?.skills?.[id];
	const sha256 = value => createHash("sha256").update(value).digest("hex");
	const bytes = readFileSync(manifestPath);
	if (sha256(bytes) !== record?.package) return false;
	const manifest = JSON.parse(bytes);
	if (sha256(source) !== manifest.files?.[relative]) return false;
	const destination = manifest.links?.[relative]?.[target];
	if (typeof destination !== "string") return false;
	if (destination.startsWith(`https://github.com/${record.repo}/blob/${record.commit}/`)) return true;
	if (!destination.split("/").every(segment =>
		segment !== "." && segment !== ".." && /^[A-Za-z0-9_.-]+$/.test(segment))) return false;
	const path = join(directory, destination);
	return existsSync(path) && realpathSync(path) === path && lstatSync(path).isFile() &&
		sha256(readFileSync(path)) === manifest.files?.[destination];
}

function markdown(cwd, files) {
	for (const file of files) {
		if (!/\.md$/i.test(file) || !existsSync(resolve(cwd, file))) continue;
		const path = resolve(cwd, file);
		if (!inside(cwd, path)) throw new Error(file + " resolves outside the checkout");
		const source = new TextDecoder("utf-8", { fatal: true }).decode(readFileSync(path));
		if (source.includes("\0") || /^(?:<{7}|>{7})(?: |$)/m.test(source))
			throw new Error(file + " contains invalid text or merge conflict markers");
		let fence;
		for (const line of source.split(/\r?\n/)) {
			const delimiter = /^\s*(`{3,}|~{3,})/.exec(line)?.[1];
			if (delimiter && !fence) fence = delimiter;
			else if (delimiter?.startsWith(fence)) fence = undefined;
			if (delimiter || fence) continue;
			const prose = line.replace(/`+[^`]*`+/g, "");
			for (const link of prose.matchAll(/\]\((<[^>]+>|[^)\s]+)/g)) {
				const target = decodeURI(link[1].replace(/^<|>$/g, "").split(/[?#]/)[0]);
				if (!target || isAbsolute(target) || /^[a-z][a-z\d+.-]*:/i.test(target) ||
					!/\.md$/i.test(target)) continue;
				const destination = resolve(dirname(path), target);
				if ((!existsSync(destination) || !inside(cwd, destination)) &&
					!packagedSkillLink(cwd, file, source, target))
					throw new Error(`${file} has an unavailable Markdown link to ${target}`);
			}
		}
	}
}

function assertProject(project) {
	if (project !== "harness" && project !== "product") throw new Error("Expected harness or product");
}

const extraChecks = Symbol("pnpm checks");

const nativeSuite = (name, ...args) => ({ ...nativeTests, name, args: [...nativeTests.args, ...args] });
const nativeWorkspace = [[nativeSuite("Workspace tests", "--bin", "broccoli", "workspace::")], workspace[1]];
const usesNativeWorkspace = cwd => existsSync(join(cwd, ".agents/cli/src/workspace/mod.rs"));
function fullBatches(project, textCheck, pkg, cwd) {
	const product = project === "product";
	const harness = !product && usesNativeWorkspace(cwd)
        ? [[nativeSuite("Rust tests", "--test", "*")],
           [nativeSuite("Harness tests", "--bin", "broccoli", "--", "--skip", "workspace::")], ...nativeWorkspace]
        : [[harnessTests], [nativeTests], ...workspace];
    const batches = {
        check: [[[artifactGate(pkg)], ...(textCheck ? [textCheck] : [])],
			product ? [...productChecks, ...rust, [web]] : harness],
		ci: product ? [[[dashboard], [webBuild], [apiBuild]], [[playwright]]] : [[[usesNativeWorkspace(cwd) ? nativeSuite("Generated project and browser", "--test", "bootstrap", "--", "--ignored", "--nocapture") : bootstrap]]],
	};
	if (product) for (const mode of ["check", "ci"]) {
		const scripts = pkg[extraChecks]?.[mode];
		if (scripts) batches[mode].push([scripts.map(name => pnpm("Project " + name, "run", name))]);
	}
	return batches;
}

function object(value, label) {
	if (!value || typeof value !== "object" || Array.isArray(value))
		throw new Error("Expected an object for " + label);
	return value;
}

function checkScript(pkg, name) {
	if (typeof name !== "string" || !/^[a-z][a-z0-9:-]*$/.test(name) ||
		["check", "check:ci", "check:project", "check:ci:project"].includes(name) ||
		!Object.hasOwn(pkg.scripts ?? {}, name) || typeof pkg.scripts[name] !== "string" ||
		!pkg.scripts[name].trim() || pkg.scripts[name].includes("check-runner.mjs") || pkg.scripts[name].includes("run.sh check-runner"))
		throw new Error("Unknown " + (pkg.packageManager?.startsWith("npm@") ? "npm" : "pnpm") +
			" check script or recursive check " + name);
}

// The candidate and its Git baseline must resolve their own profiles independently.
export function withChecks(pkg, profile) {
	if (Object.hasOwn(pkg, "broccoliChecks"))
		throw new Error("Found both .broccoli/checks.json and package.json broccoliChecks");
	const npm = pkg.packageManager?.startsWith("npm@");
	const keys = npm ? ["check", "ci", "quick", "focused", "reporters", "requireUnset"] : ["check", "ci"];
	for (const key of Object.keys(object(profile, ".broccoli/checks.json")))
		if (!keys.includes(key)) throw new Error("Unknown checks.json field " + key);
	const configured = npm ? { ...pkg, broccoliChecks: profile } : { ...pkg, [extraChecks]: profile };
	if (npm) {
		for (const name of ["roadmap", "workflow", "plan"]) checkScript(pkg, name);
		if ("requireUnset" in profile && (!Array.isArray(profile.requireUnset) ||
			profile.requireUnset.some(key => typeof key !== "string" || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(key))))
			throw new Error("Invalid checks.json requireUnset");
		if ("reporters" in profile) for (const [name, reporter] of Object.entries(object(profile.reporters, "reporters"))) {
			checkScript(pkg, name);
			if (!["vitest", "playwright"].includes(reporter)) throw new Error("Unknown test reporter for " + name);
		}
		for (const mode of ["check", "ci"]) npmBatches(configured, mode, [], Object.create(null), null);
		for (const mode of ["quick", "focused"]) if (mode in profile) {
			const groups = Object.keys(object(profile[mode], mode));
			if (groups.includes("docs")) throw new Error("The docs group is built in");
			if (groups.length) npmBatches(configured, mode, groups, {}, null);
		}
	} else {
		const seen = new Set();
		for (const mode of ["check", "ci"]) if (mode in profile) {
			if (!Array.isArray(profile[mode]) || !profile[mode].length)
				throw new Error("Expected non-empty pnpm check list for " + mode);
			for (const name of profile[mode]) {
				checkScript(pkg, name);
				if (seen.has(name)) throw new Error("Duplicate pnpm check " + name);
				seen.add(name);
			}
		}
	}
	return configured;
}

function productPackage(cwd) {
	const file = resolve(cwd, "package.json");
	const pkg = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
	const directory = resolve(cwd, ".broccoli");
	const dir = lstatSync(directory, { throwIfNoEntry: false });
	if (!dir) return pkg;
	if (!dir.isDirectory()) throw new Error("Expected a regular .broccoli directory");
	const path = resolve(directory, "checks.json");
	const stat = lstatSync(path, { throwIfNoEntry: false });
	if (!stat) return pkg;
	if (!stat.isFile() || stat.nlink !== 1 || stat.size > 262144)
		throw new Error("Expected a regular .broccoli/checks.json file up to 256 KiB");
	return withChecks(pkg, JSON.parse(readFileSync(path, "utf8")));
}

export function validateChecks(root = process.cwd()) {
	const pkg = productPackage(root);
	if (pkg.packageManager?.startsWith("npm@") && ["node .agents/scripts/check-runner.mjs product check",
		"sh .agents/cli/run.sh check-runner product check"].includes(pkg.scripts?.["check:project"])) {
		for (const mode of ["check", "ci"]) npmBatches(pkg, mode, [], Object.create(null), null);
	}
}

// Adopted npm products name their own checks. Keep runner behavior and evidence
// collection here, outside the application's domain logic.
function npmBatches(pkg, mode, groups, env, textCheck) {
	const profile = pkg.broccoliChecks;
	if (!profile) throw new Error("Missing .broccoli/checks.json or legacy package.json broccoliChecks");
	const step = script => {
		checkScript(pkg, script);
		const reporter = profile.reporters?.[script];
		if (reporter && !["vitest", "playwright"].includes(reporter))
			throw new Error("Unknown test reporter for " + script);
		const item = command(script, "npm", "run", script);
		if (reporter) return withReporter(reporter, { ...item, args: [...item.args, "--"] });
		return item;
	};
	const list = value => {
		if (!Array.isArray(value) || !value.length) throw new Error("Expected non-empty npm check list");
		return value;
	};
	const validation = artifactGate(pkg) === managedArtifacts ? managedArtifacts : { ...step("artifacts:validate"), name: "Artifacts" };
	const docs = [[validation], [command("Roadmap", "npm", "run", "roadmap", "--", "check")]];
	if (textCheck) docs.push(textCheck);
	if (mode === "ci" || mode === "check") {
		if (mode === "ci") for (const key of profile.requireUnset ?? [])
			if (env[key] !== undefined) throw new Error("Full CI requires " + key + " to be unset");
		const seen = new Set(["artifacts:validate", ...docs.flat().map(item => item.name)]);
		const batches = list(profile[mode]).map(batch => list(batch).map(lane => list(lane).map(script => {
			if (seen.has(script)) throw new Error("Duplicate npm check " + script);
			seen.add(script);
			return step(script);
		})));
		return [docs, ...batches];
	}
	if (!["quick", "focused"].includes(mode) || (mode === "focused" && !groups.length))
		throw new Error("Unknown mode or missing focused check group");
	const batches = [docs];
	if (mode === "quick" || groups.some(group => group !== "docs"))
		batches.push([[step("plan")], [command("Workflow rules", "npm", "run", "workflow", "--", "check")]]);
	for (const group of new Set(groups)) {
		if (group === "docs") continue;
		if (!["web", "browser", "rust"].includes(group)) throw new Error("Unknown npm check group");
		batches.push([list(profile[mode]?.[group]).map(step)]);
	}
	return batches;
}

export function requiredFullChecks(project, cwd, env, pkg = productPackage(cwd)) {
	assertProject(project);
	const docs = documentation(cwd).length || filesFrom(env.BROCCOLI_DOC_FILES).some(file => file.endsWith(".md"));
	if (project === "product" && pkg.packageManager?.startsWith("npm@"))
		return npmBatches(pkg, "ci", [], env, docs ? [{ name: "Markdown" }] : null).flat(2).map(step => step.name);
	const batches = fullBatches(project, docs ? [{ name: "Markdown" }] : null, pkg, cwd);
	return [...batches.check, ...batches.ci].flat(2).map(step => step.name);
}

export function mustRun(step) {
	return step.file === "npm" || [webBuild, apiBuild, playwright].includes(step);
}

export function cheapLane(lane) {
	return lane.every(step => step.check || [artifacts, managedArtifacts, roadmap, rustFormat].includes(step) ||
		productChecks.some(check => check.includes(step)));
}

const moduleScriptPrefix = "test:module:";
const moduleScriptName = /^test:module:([a-z][a-z0-9-]*):(unit|contract|browser)$/;

export function moduleScript(step) {
	if (["npm", "pnpm"].includes(step.file) && step.args[0] === "run" && moduleScriptName.test(step.args[1]))
		return step.args[1];
}

function registeredModules(pkg, full) {
	const counts = new Map();
	for (const step of full.flat(2)) {
		const script = moduleScript(step);
		if (script) counts.set(script, (counts.get(script) ?? 0) + 1);
	}
	const scripts = new Map();
	for (const script of Object.keys(pkg.scripts ?? {})) {
		if (!script.startsWith(moduleScriptPrefix)) continue;
		const match = moduleScriptName.exec(script);
		if (!match) throw new Error("Invalid module check script " + script);
		if (counts.get(script) !== 1)
			throw new Error("Module check script must appear exactly once in full checks: " + script);
		scripts.set(script, match.slice(1));
	}
	return scripts;
}

function selectBatches(full, selected) {
	return full.map(batch => batch.map(lane => lane.filter(step => selected.has(moduleScript(step))))
		.filter(lane => lane.length)).filter(batch => batch.length);
}

function moduleBatches(project, [slug, kind, ...extra], cwd, env) {
	if (project !== "product" || extra.length || (slug !== "--all" && !/^[a-z][a-z0-9-]*$/.test(slug ?? "")) ||
		(kind !== undefined && !["unit", "contract", "browser"].includes(kind)))
		throw new Error("Usage: check-runner product module <slug|--all> [unit|contract|browser]");
	const pkg = productPackage(cwd);
	let full;
	if (pkg.packageManager?.startsWith("npm@")) {
		full = npmBatches(pkg, "ci", [], env, null);
	} else {
		const { check, ci } = fullBatches(project, null, pkg, cwd);
		full = [...check, ...ci];
	}
	const selected = new Set();
	for (const [script, [module, checkKind]] of registeredModules(pkg, full))
		if ((slug === "--all" || slug === module) && (kind === undefined || kind === checkKind))
			selected.add(script);
	if (!selected.size) throw new Error("No module checks match " + [slug, kind].filter(Boolean).join(" "));
	return selectBatches(full, selected);
}

const validImpactPath = path => typeof path === "string" &&
	path.length > 0 && !/[^A-Za-z0-9._@+/-]/.test(path) &&
	path.replace(/\/$/, "").split("/").every(part => part !== "" && part !== "." && part !== "..");

const checkInputs = new Set([".gitmodules", "package.json", "Cargo.toml", "Cargo.lock", "pnpm-workspace.yaml",
	"package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock", "bun.lockb",
	"rust-toolchain", "rust-toolchain.toml"]);

function moduleImpact(pkg, full, paths) {
	const scripts = registeredModules(pkg, full);
	const slugs = new Set([...scripts.values()].map(([slug]) => slug));
	const map = object(pkg.broccoliImpact, "broccoliImpact");
	const entries = Object.entries(map);
	if (!entries.length || entries.length !== slugs.size || entries.some(([slug]) => !slugs.has(slug)))
		throw new Error("broccoliImpact must match the registered CI modules");
	const consumers = new Map([...slugs].map(slug => [slug, []]));
	for (const [slug, entry] of entries) {
		object(entry, "broccoliImpact." + slug);
		if (Object.keys(entry).length !== 2 || !Array.isArray(entry.paths) || !entry.paths.length ||
			!entry.paths.every(validImpactPath) || !Array.isArray(entry.dependsOn) ||
			!entry.dependsOn.every(provider => slugs.has(provider)))
			throw new Error("Invalid broccoliImpact entry " + slug);
		for (const provider of entry.dependsOn) consumers.get(provider).push(slug);
	}
	const selected = new Set();
	const explanation = [];
	for (const path of paths) {
		if (!validImpactPath(path)) throw new Error("Unsupported changed path");
		if (/^\.(agents|broccoli|github)\//.test(path) || checkInputs.has(path.split("/").at(-1)))
			throw new Error("Check input changed: " + path);
		const owners = entries.filter(([, entry]) => entry.paths.some(prefix =>
			prefix.endsWith("/") ? path.startsWith(prefix) : path === prefix));
		if (!owners.length) throw new Error("Unowned path: " + path);
		for (const [slug] of owners) {
			selected.add(slug);
			explanation.push("Affected " + slug + " <- " + path);
		}
	}
	// Iterating a Set also visits consumers appended during traversal.
	for (const provider of selected) for (const consumer of consumers.get(provider)) {
		if (selected.has(consumer)) continue;
		selected.add(consumer);
		explanation.push("Affected " + consumer + " -> " + provider);
	}
	const chosen = new Set([...scripts].filter(([, [slug]]) => selected.has(slug)).map(([script]) => script));
	return { batches: selectBatches(full, chosen), explanation };
}

export function affectedBatches(cwd, env, comparison) {
	const pkg = productPackage(cwd);
	const full = [
		...(pkg.packageManager?.startsWith("npm@") ? [] : checkBatches("product", "check", [], cwd, env)),
		...checkBatches("product", "ci", [], cwd, env),
	];
	try {
		if (!comparison) throw new Error("Git comparison unavailable");
		if (comparison.merged) throw new Error("Git comparison contains a merge");
		if (!comparison.files.length) throw new Error("No changed paths");
		return moduleImpact(pkg, full, comparison.files);
	} catch (error) {
		return { batches: full, explanation: ["Full CI: " + error.message] };
	}
}

export function checkBatches(project, mode, groups, cwd, env) {
	if (mode === "module") return moduleBatches(project, groups ?? [], cwd, env);
	if (project === "adopted") {
		const profile = readAdoption(cwd);
		if (!profile?.checks.length) throw new Error("No native checks configured in .broccoli/adoption.json.");
		if (!["quick", "ci"].includes(mode)) throw new Error("Unsupported adopted check mode");
		const packageFile = resolve(cwd, "package.json");
		const scripts = existsSync(packageFile) ? JSON.parse(readFileSync(packageFile, "utf8")).scripts : {};
		return [[[...profile.checks.map(([file, ...args]) => {
			const step = command([file, ...args].join(" "), file, ...args);
			if (file === "cargo") return withReporter("cargo", { ...step, name: "Rust tests", requireCargoTests: true });
			if (file === "python3" && args[1] === "pytest") return withReporter("pytest", step);
			if (file === "python3" && args[1] === "unittest") return { ...step, requireUnittest: true };
			if (args[0] === "run" && /(?:^|\s)node\s+--test\b/.test(scripts?.[args[1]] ?? ""))
				return withReporter("adopted-js", step);
			return step;
		})]]];
	}
	assertProject(project);
	const product = project === "product";
	const changedDocs = filesFrom(env.BROCCOLI_DOC_FILES ??
		(mode === "quick" ? env.BROCCOLI_QUICK_FILES : undefined)).filter(file => file.endsWith(".md"));
	// Also check inbound links after moves and deletions.
	const pkg = product ? productPackage(cwd) : {};
	const npm = pkg.packageManager?.startsWith("npm@");
	const allDocs = mode === "check" || (npm && mode === "ci") || changedDocs.some(file => !existsSync(resolve(cwd, file)));
	const files = allDocs ? [...new Set([...documentation(cwd), ...changedDocs])] : changedDocs;
	const textCheck = [{ name: "Markdown", check: () => markdown(realpathSync(cwd), files) }];
	if (npm) return npmBatches(pkg, mode, groups, env, files.length ? textCheck : null);
	const docs = [[artifactGate(pkg)], [roadmap], textCheck];
	if (mode === "check" || mode === "ci")
		return fullBatches(project, files.length ? textCheck : null, pkg, cwd)[mode];
	if (mode === "quick") {
		if (groups.some(group => !product || (group !== "web" && group !== "rust")))
			throw new Error("Unknown quick check group");
		const files = filesFrom(env.BROCCOLI_QUICK_FILES);
		const webFiles = files.filter(file => /^apps\/web\/src\/.+\.(?:[cm]?[jt]sx?|jsonc?|css)$/i.test(file))
			.map(file => file.slice("apps/web/".length));
		const lanes = [...docs, ...(product ? productChecks : [])];
		if (groups.includes("web") && webFiles.length)
			lanes.push([pnpm("Web lint", "--filter", "web", "exec", "biome", "check", ...webFiles)]);
		if (groups.includes("rust")) lanes.push([rustFormat]);
		return [lanes];
	}
	if (mode !== "focused") throw new Error("Unknown check mode");
	const available = product
		? { docs, web: [[web]], rust, browser: [[webBuild], [apiBuild]] }
		: { docs, workspace: usesNativeWorkspace(cwd) ? nativeWorkspace : workspace };
	if (!groups.length || groups.some(group => !Object.hasOwn(available, group)))
		throw new Error("Unknown or missing focused check group");
	const lanes = [...new Set(groups)].flatMap(group => available[group]);
	if (product && groups.some(group => group !== "docs")) lanes.push(...productChecks);
	const cheap = lane => docs.includes(lane) || productChecks.includes(lane) || lane[0] === rustFormat;
	const batches = [lanes.filter(cheap), lanes.filter(lane => !cheap(lane))];
	if (groups.includes("browser")) batches.push([[playwright]]);
	return batches;
}
