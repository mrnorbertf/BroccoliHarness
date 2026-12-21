import { spawn } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { testResults } from "./test-results.mjs";

const command = (name, file, ...args) => ({ name, file, args });
const pnpm = (name, ...args) => command(name, "pnpm", ...args);
const cargo = (name, ...args) => command(name, "cargo", ...args);
const node = (name, ...args) => command(name, process.execPath, ...args);

const withReporter = (testRunner, step) => ({ ...step, testRunner });
const spec = pnpm("OpenSpec", "spec:validate");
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
	if (existsSync(resolve(cwd, "docs")) && inside(cwd, resolve(cwd, "docs"))) collect("docs");
	return files.filter(file => existsSync(resolve(cwd, file)));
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
				if (!existsSync(destination) || !inside(cwd, destination))
					throw new Error(`${file} has an unavailable Markdown link to ${target}`);
			}
		}
	}
}

function execute(step, cwd, env, scenarioId) {
	if (step.check) {
		try { step.check(); return { passed: true }; }
		catch (error) { console.error(error.message); return { passed: false }; }
	}
	return new Promise(done => {
		const results = testResults(step, cwd, env, scenarioId);
		const child = spawn(results?.command ?? step.file, results?.args ?? step.args, {
			cwd, env: results?.env ?? env, stdio: results?.pipe ? ["inherit", "pipe", "inherit"] : "inherit",
		});
		if (results?.pipe) results.observe(child.stdout);
		child.once("error", error => console.error(error.message));
		child.once("close", status => {
			const passed = status === 0;
			done({ passed, ...(results && { passedTests: results.finish(passed) }) });
		});
	});
}

async function runBatches(batches, cwd, env, onStep, reuse = []) {
	// A prior failure can change order only within a batch. Preserve serial lanes.
	const priority = new Set((env.BROCCOLI_FAILED_CHECKS ?? "").split(","));
	const failed = lane => lane.some(step => priority.has(step.name));
	// Publish prior evidence even when the first retried lane fails again.
	// Always recreate build artifacts in the new checkout before Playwright.
	const pending = step => {
		if ([webBuild, apiBuild, playwright].includes(step) || !reuse.includes(step.name)) return true;
		onStep({ name: step.name, status: "reused" });
		return false;
	};
	const ordered = batches.flatMap(batch => {
		const lanes = batch.map(lane => lane.filter(pending)).filter(lane => lane.length);
		// Only cheap failures warrant a barrier. Start failed suites and builds
		// first, then launch their independent peers without waiting.
		const retry = lanes.filter(failed);
		const cheap = lane => lane.every(step => step.check || [spec, roadmap, rustFormat].includes(step) ||
			productChecks.some(check => check.includes(step)));
		return [retry.filter(cheap), [...retry.filter(lane => !cheap(lane)), ...lanes.filter(lane => !failed(lane))]];
	});
	// A nested test or generated project has its own runs. The parent step
	// measures their combined wall time.
	const childEnv = { ...env };
	delete childEnv.BROCCOLI_CHECK_TIMINGS_FILE;
	delete childEnv.BROCCOLI_SCENARIO_ID;
	delete childEnv.BROCCOLI_DOC_FILES;
	delete childEnv.BROCCOLI_QUICK_FILES;
	delete childEnv.BROCCOLI_FAILED_CHECKS;
	for (const lanes of ordered) {
		const results = await Promise.all(lanes.map(async lane => {
			for (const step of lane) {
				const started = performance.now();
				const { passed, passedTests } = await execute(step, cwd, childEnv, env.BROCCOLI_SCENARIO_ID);
				const durationMs = Math.round(performance.now() - started);
				onStep({ name: step.name, durationMs, status: passed ? "passed" : "failed",
					...(passedTests?.length && { passedTests }) });
				if (!passed) return false;
			}
			return true;
		}));
		if (results.includes(false)) return false;
	}
	return true;
}

function assertProject(project) {
	if (project !== "harness" && project !== "product") throw new Error("Expected harness or product");
}

function fullBatches(project, textCheck) {
	const product = project === "product";
	return {
		check: [[[spec], ...(textCheck ? [textCheck] : [])],
			product ? [...productChecks, ...rust, [web]] : [[harnessTests], ...workspace]],
		ci: product ? [[[dashboard], [webBuild], [apiBuild]], [[playwright]]] : [[[bootstrap]]],
	};
}

export function requiredFullChecks(project, cwd, env) {
	assertProject(project);
	const docs = documentation(cwd).length || filesFrom(env.BROCCOLI_DOC_FILES).some(file => file.endsWith(".md"));
	const batches = fullBatches(project, docs ? [{ name: "Markdown" }] : null);
	return [...batches.check, ...batches.ci].flat(2).map(step => step.name);
}

export async function runChecks({
	cwd = process.cwd(), env = process.env, project, groups, mode = "focused", reuse, onStep = () => {},
}) {
	assertProject(project);
	const product = project === "product";
	const changedDocs = filesFrom(env.BROCCOLI_DOC_FILES ??
		(mode === "quick" ? env.BROCCOLI_QUICK_FILES : undefined)).filter(file => file.endsWith(".md"));
	// Also check inbound links after moves and deletions.
	const allDocs = mode === "check" || changedDocs.some(file => !existsSync(resolve(cwd, file)));
	const files = allDocs ? [...new Set([...documentation(cwd), ...changedDocs])] : changedDocs;
	const textCheck = [{ name: "Markdown", check: () => markdown(realpathSync(cwd), files) }];
	const docs = [[spec], [roadmap], textCheck];
	if (mode === "check" || mode === "ci")
		return runBatches(fullBatches(project, files.length ? textCheck : null)[mode], cwd, env, onStep);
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
		return runBatches([lanes], cwd, env, onStep);
	}
	if (mode !== "focused") throw new Error("Unknown check mode");
	const available = product
		? { docs, web: [[web]], rust, browser: [[webBuild], [apiBuild]] }
		: { docs, workspace };
	if (!groups.length || groups.some(group => !Object.hasOwn(available, group)))
		throw new Error("Unknown or missing focused check group");
	const lanes = [...new Set(groups)].flatMap(group => available[group]);
	if (product && groups.some(group => group !== "docs")) lanes.push(...productChecks);
	const cheap = lane => docs.includes(lane) || productChecks.includes(lane) || lane[0] === rustFormat;
	const batches = [lanes.filter(cheap), lanes.filter(lane => !cheap(lane))];
	if (groups.includes("browser")) batches.push([[playwright]]);
	return runBatches(batches, cwd, env, onStep, reuse);
}

if (import.meta.main ?? (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)) {
	const [project, mode, ...groups] = process.argv.slice(2);
	try {
		if (!mode || (groups.length && ["check", "ci"].includes(mode)))
			throw new Error("Usage: check-runner.mjs <harness|product> <check|ci|focused|quick> [groups...]");
		const timingFile = process.env.BROCCOLI_CHECK_TIMINGS_FILE;
		const passed = await runChecks({
			project, mode, groups,
			onStep: step => {
				if (timingFile) appendFileSync(timingFile, JSON.stringify(step) + "\n", { mode: 0o600 });
			},
		});
		process.exitCode = passed ? 0 : 1;
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
