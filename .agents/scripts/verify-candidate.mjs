import { requiredFullChecks, withChecks } from "./check-inventory.mjs";
import { standardProject } from "./verification-plan.mjs";
import { withCargoCache } from "./cargo-cache.mjs";
import { adoptionPath, parseAdoption, preserveChecks, readAdoption } from "./adopted.mjs";
import { spawnSync } from "node:child_process";
import {
	appendFileSync, chmodSync, copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync,
	readFileSync, readlinkSync, realpathSync, rmSync, statfsSync, symlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { delimiter, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

const paths = (output) => output.toString("utf8").split("\0").filter(Boolean);

function within(path, root) {
	const rel = relative(root, path);
	return !isAbsolute(rel) && rel !== ".." && !rel.startsWith(".." + sep);
}

function gitEnv(env) {
	const local = [
		"GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_INDEX_FILE",
		"GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE",
		"GIT_PREFIX", "GIT_QUARANTINE_PATH",
	];
	const clean = { ...env };
	for (const key of local) delete clean[key];
	return clean;
}

function executeGit(cwd, env, args, input) {
	return spawnSync("git", ["-c", "core.hooksPath=/dev/null", ...args], {
		cwd, env, input, maxBuffer: 64 * 1024 ** 2,
	});
}

function requiredGit(cwd, env, args, input) {
	const result = executeGit(cwd, env, args, input);
	if (result.status !== 0) throw new Error("Git could not " + args.join(" ").split(" ")[0] + " the candidate");
	return result.stdout;
}

function localCargoDirectory(target, path) {
	if (isAbsolute(path) || (sep === "\\" && /^[a-z]:/i.test(path))) return false;
	const parts = path.split(sep === "\\" ? /[\/\\]/ : "/").filter(part => part && part !== ".");
	let current = target;
	for (const part of parts) {
		if (part === ".." || part === ".git") return false;
		current = join(current, part);
		const info = lstatSync(current, { throwIfNoEntry: false });
		if (info && !info.isDirectory()) return false;
	}
	return parts.length > 0;
}

function isolateCargoOutputs(target, env) {
	const output = join(dirname(target), "cargo-output");
	let explicit = false;
	let isolated = false;
	for (const key of ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"]) {
		if (!env[key]) continue;
		explicit = true;
		if (!localCargoDirectory(target, env[key])) {
			env[key] = output;
			isolated = true;
		}
	}
	if (!explicit) {
		isolated = env.BROCCOLI_CARGO_CACHE === "1" || !localCargoDirectory(target, "target") ||
			executeGit(target, env, ["check-ignore", "-q", "--", "target/"]).status !== 0;
		env.CARGO_TARGET_DIR = isolated ? output : join(target, "target");
	}
	if (isolated) console.log("Cargo artifacts: isolated because Rust embeds CARGO_MANIFEST_DIR");
}

function candidateInputs(source, target, env, files) {
	const minimum = env.BROCCOLI_MIN_FREE_MIB ?? "256";
	if (!/^\d+$/.test(minimum) || Number(minimum) > 4294967295)
		throw new Error("Invalid BROCCOLI_MIN_FREE_MIB");
	let bytes;
	try {
		const volume = statfsSync(target);
		bytes = volume.bavail * volume.bsize;
	} catch { console.warn("Temporary disk space unavailable"); }
	if (bytes < Number(minimum) * 1048576)
		throw new Error("Insufficient temporary disk space: " + Math.floor(bytes / 1048576) +
			" MiB free, need " + minimum + " MiB. Free space or change TMPDIR.");
	let embedded = false;
	for (const file of files) {
		const rust = file.endsWith(".rs");
		const test = /(^|\/)(tests?|__tests__|e2e)\/|[.](test|spec)[.]/.test(file);
		if (!(rust || test && /[.](?:[cm]?[jt]sx?|py)$/.test(file))) continue;
		const text = readFileSync(join(target, file), "utf8");
		if (rust && /\benv!\s*\(\s*"CARGO_MANIFEST_DIR"/.test(text)) embedded = true;
		if (!test) continue;
		for (const line of text.split("\n")) {
			if (/^\s*(#|\/\/)/.test(line)) continue;
			const reads = /\b(?:readFileSync|readFile|read_to_string|open)\s*\(\s*["'](?:\.\/)?((?:[\w.-]+\/)*(?:fixtures?|projects|testdata)\/[\w./-]+)["']/g;
			for (const [, name] of line.matchAll(reads)) {
				const parts = name.split("/");
				if (parts.some(part => [".", "..", ".git", ""].includes(part)) || existsSync(join(target, name))) continue;
				const local = join(source, name);
				if (lstatSync(local, { throwIfNoEntry: false })?.isFile() && realpathSync(local) === local)
					throw new Error("Local fixture " + name + " used by " + file +
						" is missing from isolated verification. Track a safe fixture or generate it in test setup.");
			}
		}
	}
	if (embedded) isolateCargoOutputs(target, env);
}

function copyCandidate(source, target, env) {
	const index = requiredGit(source, env, ["ls-files", "--stage", "-z"]);
	for (const entry of paths(index)) {
		const [mode, , stage] = entry.slice(0, entry.indexOf("\t")).split(" ");
		if (mode === "160000") throw new Error("Isolated verification does not support Git submodules");
		if (stage !== "0") throw new Error("Resolve Git index conflicts before verification");
	}
	requiredGit(target, env, ["read-tree", "--empty"]);
	requiredGit(target, env, ["update-index", "-z", "--index-info"], index);
	const files = requiredGit(source, env, ["ls-files", "--cached", "--others", "--exclude-standard", "-z"]);
	const links = [];
	const inputs = [];
	const parents = new Map([[source, true]]);
	function hasDirectoryParents(path) {
		if (!parents.has(path)) {
			const ok = hasDirectoryParents(dirname(path)) &&
				!!lstatSync(path, { throwIfNoEntry: false })?.isDirectory();
			parents.set(path, ok);
		}
		return parents.get(path);
	}
	for (const file of new Set(paths(files))) {
		const from = join(source, file);
		const to = join(target, file);
		if (!within(from, source) || !within(to, target))
			throw new Error("Git returned a path outside the candidate");
		// A tracked directory replaced with a file or symlink represents deleted descendants.
		if (!hasDirectoryParents(dirname(from))) continue;
		const info = lstatSync(from, { throwIfNoEntry: false });
		if (!info || info.isDirectory()) continue;
		mkdirSync(dirname(to), { recursive: true });
		if (info.isSymbolicLink()) {
			const link = readlinkSync(from);
			if (isAbsolute(link) || !within(resolve(dirname(to), link), target))
				throw new Error("Candidate contains a symlink outside its worktree");
			symlinkSync(link, to);
			links.push(to);
		} else if (info.isFile()) {
			copyFileSync(from, to);
			inputs.push(file);
			chmodSync(to, info.mode & 0o7777);
		} else throw new Error("Candidate contains an unsupported file type");
	}
	for (const link of links) {
		if (existsSync(link) && !within(realpathSync(link), target))
			throw new Error("Candidate contains a symlink outside its worktree");
	}
	// Populate stat data for unchanged files. Git returns 1 for ordinary unstaged edits.
	const refreshed = executeGit(target, env, ["update-index", "--refresh"]);
	if (![0, 1].includes(refreshed.status)) throw new Error("Git could not refresh the candidate index");
	return inputs;
}

// Private subprocess for validated focused retries. The public check runner
// accepts no skip flags or environment overrides.
if (import.meta.main) {
	const { runChecks } = await import("./check-runner.mjs");
	const { project, groups, reuse } = JSON.parse(readFileSync(0, "utf8"));
	const passed = await runChecks({ project, groups, reuse, onStep: step =>
		appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify(step) + "\n") });
	process.exitCode = passed ? 0 : 1;
}

function manifest(cwd) {
	const file = join(cwd, "package.json");
	return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
}

const jsTestFile = /\.(?:test|spec)\.[cm]?[jt]sx?$/;
const testImports = /\bfrom\s*["'](vitest|@playwright\/test)["']/g;
const testCall = /(?<![\w$.])(?:it|test)(?:\.only)?\s*\(\s*(?:(["'`])((?:\\[\s\S]|(?!\1)[^\\\r\n])*)\1)?/g;
const stringsAndComments = /"(?:\\[\s\S]|[^"\\\r\n])*"|'(?:\\[\s\S]|[^'\\\r\n])*'|`(?:\\[\s\S]|[^`\\])*`|\/\*[\s\S]*?\*\/|\/\/[^\r\n]*/g;

function selectedEvidenceSuites(root, pkg, files, plan, packages) {
	if (!pkg.packageManager?.startsWith("npm@")) {
		const includes = group => plan.level === "full" || plan.groups.includes(group);
		return [
			...(includes("web") ? [{ runner: "vitest", directory: "apps/web", reported: true }] : []),
			...(includes("browser") ? [{ runner: "playwright", directory: ".", reported: true }] : []),
		];
	}
	const extension = ".broccoli/checks.json";
	if (files.has(extension) && Object.hasOwn(pkg, "broccoliChecks")) return [];
	const profile = files.has(extension) ? manifestAt(root, extension) : pkg.broccoliChecks;
	const selected = plan.level === "full" ? profile?.ci?.flat?.(Infinity) :
		plan.groups.flatMap(group => profile?.focused?.[group] ?? []);
	if (!Array.isArray(selected)) return [];
	const suites = [];
	for (const script of selected) {
		if (typeof script !== "string") continue;
		const reporter = profile.reporters?.[script];
		const seen = new Set();
		function inspect(directory, name) {
			const key = directory + ":" + name;
			if (seen.has(key) || seen.size >= 32) return;
			seen.add(key);
			const command = packages.get(directory)?.scripts?.[name];
			if (typeof command !== "string") return;
			for (const part of command.split(/\s*(?:&&|;)\s*/)) {
				const direct = /(?:^|[\s/])(vitest|playwright)\s+(?:run|test)\b/.exec(part)?.[1];
				if (direct) suites.push({ runner: direct, directory, script, reported: reporter === direct });
				const run = /^npm\s+(?:run(?:-script)?\s+)?([\w:-]+)(?:\s+(?:--workspace[= ]|-w\s+)([\w@./-]+))?\s*$/.exec(part);
				if (run) {
					const [, target, workspace] = run;
					if (!workspace) inspect(directory, target);
					else for (const [path, workspacePackage] of packages)
						if (workspacePackage?.name === workspace || path === workspace)
							inspect(path, target);
				}
				const sequence = /^run-[sp]\s+([\w: -]+)$/.exec(part)?.[1];
				if (sequence) for (const target of sequence.trim().split(/\s+/)) inspect(directory, target);
			}
		}
		const before = suites.length;
		inspect(".", script);
		if (suites.length === before && ["vitest", "playwright"].includes(reporter))
			suites.push({ runner: reporter, directory: ".", script, reported: true });
	}
	return suites;
}

function manifestAt(root, path) {
	const file = join(root, path);
	if (lstatSync(file).size > 262144) return;
	try { return JSON.parse(readFileSync(file, "utf8")); }
	catch { return undefined; }
}

function evidencePreflight(root, pkg, inputs, plan, id) {
	if (!Array.isArray(plan?.scenarios) || !/^[a-z][a-z0-9-]{0,62}$/.test(id ?? "") ||
		plan.project !== "product" || standardProject(pkg) !== "product") return;
	const files = new Set(inputs);
	const packages = new Map([[".", pkg]]);
	if (pkg.packageManager?.startsWith("npm@")) for (const path of files) {
		if (path.endsWith("/package.json")) packages.set(dirname(path), manifestAt(root, path));
	}
	const suites = selectedEvidenceSuites(root, pkg, files, plan, packages);
	if (!suites.length) return;
	const prefix = "[" + id + "] ";
	const declarations = [];
	let uncertain = false;
	for (const path of files) {
		if (!jsTestFile.test(path)) continue;
		const file = join(root, path);
		if (lstatSync(file).size > 262144) {
			uncertain = true;
			continue;
		}
		// Preserve positions so a quoted fixture cannot be mistaken for a declaration.
		const strings = [];
		const source = readFileSync(file, "utf8").replace(stringsAndComments, (token, offset) => {
			if (token.startsWith("/")) return " ".repeat(token.length);
			strings.push([offset, offset + token.length]);
			return token;
		});
		const generated = source.includes("BROCCOLI_SCENARIO_ID");
		const attributed = source.includes(prefix.trimEnd());
		uncertain ||= generated;
		const imports = new Set([...source.matchAll(testImports)].map(match => match[1]));
		const runner = imports.size === 1 ? (imports.has("vitest") ? "vitest" : "playwright") : undefined;
		if (!runner) {
			uncertain ||= attributed;
			continue;
		}
		let directory = dirname(path);
		if (pkg.packageManager?.startsWith("npm@")) {
			while (!packages.has(directory)) directory = dirname(directory);
		} else directory = runner === "vitest" && path.startsWith("apps/web/") ? "apps/web" : ".";
		const relevant = suites.filter(suite => suite.runner === runner && suite.directory === directory);
		let string = 0;
		const calls = [...source.matchAll(testCall)].filter(call => {
			while (strings[string]?.[1] <= call.index) string++;
			return (strings[string]?.[0] ?? Infinity) > call.index;
		});
		if (attributed && (!calls.length || /(?<![\w$.])(?:it|test)\s*\.\s*(?!only\b)\w+/.test(source) ||
			/\b(?:it|test)\s+as\s+\w/.test(source))) uncertain = true;
		for (const call of calls) {
			const [, quote, title] = call;
			if (title === undefined) uncertain = true;
			else if (quote === "`" && title.includes("${"))
				uncertain ||= title.startsWith("${") || title.startsWith("[${") || attributed;
			else if (title.includes("\\")) uncertain ||= attributed;
			else if (!/^\s*,/.test(source.slice(call.index + call[0].length)))
				uncertain ||= !/^\[[a-z][a-z0-9-]*\] /.test(title) || title.startsWith(prefix);
			else declarations.push({ title, path, runner, relevant });
		}
	}
	if (!declarations.some(test => test.relevant.length)) return;
	const rust = id.replaceAll("-", "_");
	const rustModule = new RegExp("\\bmod\\s+" + rust + "\\b");
	if (inputs.some(path => path.endsWith(".rs") && (path.split("/").includes(rust) ||
		path.endsWith("/" + rust + ".rs") || path === rust + ".rs" ||
		lstatSync(join(root, path)).size > 262144 || rustModule.test(readFileSync(join(root, path), "utf8"))))) return;
	const errors = [];
	for (const name of plan.scenarios.length ? plan.scenarios : [null]) {
		const matching = declarations.filter(({ title }) =>
			name === null ? title.startsWith(prefix) && title.slice(prefix.length).trim() : title === prefix + name);
		if (!matching.length) {
			if (!uncertain) errors.push("Missing passing tests — no declaration for " + prefix +
				(name ?? "<test title>") + ". Check the task ID and exact scenario title");
			continue;
		}
		if (matching.some(test => test.relevant.some(suite => suite.reported))) continue;
		const unreported = matching.find(test => test.relevant.length);
		if (unreported) {
			const scripts = unreported.relevant.map(suite => suite.script);
			errors.push("Missing " + unreported.runner + " reporter for " + unreported.path +
				" in selected scripts [" + [...new Set(scripts)].join(", ") + "]. Configure the test script reporter or use --full");
		}
	}
	if (errors.length) throw new Error([...new Set(errors)].join(". "));
}

function fullContract(cwd, env, base) {
	const required = new Set();
	// Candidate edits cannot opt an established standard project out of its gates.
	if (/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(base)) {
		const pkg = executeGit(cwd, env, ["show", base + ":package.json"]);
		if (pkg.status === 0) {
			let baseline = JSON.parse(pkg.stdout);
			const project = standardProject(baseline);
			if (project) {
				const path = ".broccoli/checks.json";
				const entry = requiredGit(cwd, env, ["ls-tree", base, "--", path]).toString();
				if (entry) {
					if (!/^100(644|755) blob /.test(entry)) throw new Error("Invalid baseline " + path);
					baseline = withChecks(baseline, JSON.parse(requiredGit(cwd, env, ["show", base + ":" + path])));
				}
				for (const name of requiredFullChecks(project, cwd, env, baseline)) required.add(name);
			}
		}
	}
	const file = join(cwd, "package.json");
	const project = existsSync(file) && standardProject(JSON.parse(readFileSync(file, "utf8")));
	if (project) for (const name of requiredFullChecks(project, cwd, env)) required.add(name);
	return [...required];
}

function adoptionFor(cwd, env, base, taskProfile) {
	const candidate = readAdoption(cwd);
	preserveChecks(taskProfile, candidate);
	const ref = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(base) ? base : "HEAD";
	const entry = executeGit(cwd, env, ["ls-tree", ref, "--", adoptionPath]);
	if (entry.status === 0 && entry.stdout.length) {
		if (!/^100(644|755) blob /.test(entry.stdout.toString())) throw new Error("Invalid baseline " + adoptionPath);
		const baseline = parseAdoption(requiredGit(cwd, env, ["show", ref + ":" + adoptionPath]).toString("utf8"));
		preserveChecks(baseline, candidate);
	}
	return candidate;
}

function runCheck(cwd, env, revision, sha, isolated, plan, steps, reuse = [], base, taskProfile) {
	const focused = plan?.level === "focused";
	let required;
	let adopted;
	try {
		adopted = adoptionFor(cwd, env, base, taskProfile);
		required = focused && !adopted ? [] : fullContract(cwd, env, base);
		if (adopted) {
			if (!isolated) throw new Error("Adopted checks require a Git candidate with a committed base");
			if (required.length) throw new Error("Adoption cannot replace required standard CI");
			if (!adopted.checks.length) throw new Error("No native checks configured in " + adoptionPath);
			required = adopted.checks.map(command => command[0] === "cargo" ? "Rust tests" : command.join(" "));
		}
	}
	catch (error) {
		return { isolated, status: null, kind: "failed", detail: "Invalid check inventory: " + error.message };
	}
	const first = steps.length;
	const npm = manifest(cwd).packageManager?.startsWith("npm@");
	const command = adopted || focused ? process.execPath : npm ? "npm" : "pnpm";
	// Older or customized candidates run their own CLI without partial reuse.
	if (!focused || (reuse.length && !["check-runner.mjs", "check-inventory.mjs", "verify-candidate.mjs"].every(file =>
		existsSync(join(cwd, ".agents/scripts", file)) &&
		readFileSync(join(cwd, ".agents/scripts", file)).equals(readFileSync(new URL(file, import.meta.url)))))) reuse = [];
	const args = adopted ? [fileURLToPath(new URL("./check-runner.mjs", import.meta.url)), "adopted", "ci"]
		: reuse.length ? [".agents/scripts/verify-candidate.mjs"] : focused
		? [".agents/scripts/check-runner.mjs", plan.project, "focused", ...plan.groups]
		: npm ? ["run", "check:ci"] : ["check:ci"];
	const dir = mkdtempSync(join(tmpdir(), "broccoli-timings-"));
	const timingFile = join(dir, "steps.jsonl");
	const start = performance.now();
	let result;
	try {
		result = spawnSync(command, args, {
			...(reuse.length && { input: JSON.stringify({ project: plan.project, groups: plan.groups,
				reuse: reuse.map(step => step.name) }) }),
			cwd, stdio: reuse.length ? ["pipe", "inherit", "inherit"] : "inherit",
			env: { ...env, BROCCOLI_CHECK_TIMINGS_FILE: timingFile, BROCCOLI_EVIDENCE_VERSION: "2" },
		});
		const info = lstatSync(timingFile, { throwIfNoEntry: false });
		if (info && (!info.isFile() || info.size > 64 * 1024 ** 2))
			return { isolated, status: result.status, kind: "failed", detail: "Invalid check report" };
		if (info?.size) {
			for (const line of readFileSync(timingFile, "utf8").trim().split("\n")) {
				const { name, durationMs, status, passedTests, diagnostic } = JSON.parse(line);
				if (!focused && status !== "passed" && status !== "failed")
					return { isolated, status: result.status, kind: "failed", detail: "Invalid full CI result for " + name };
				if (status === "reused") {
					const original = reuse.find(step => step.name === name);
					if (!original) throw new Error("Unexpected reused check");
					steps.push({ ...original, status });
				} else if (typeof name === "string" && Number.isSafeInteger(durationMs) && durationMs >= 0 &&
					["passed", "failed"].includes(status)) {
					const step = { name, durationMs, status };
					if (status === "failed" && typeof diagnostic === "string")
						step.diagnostic = diagnostic.slice(0, 1000);
					if (status === "passed" && Array.isArray(passedTests) &&
						passedTests.every(test => typeof test === "string")) step.passedTests = passedTests;
					steps.push(step);
				} else if (!focused) return { isolated, status: result.status, kind: "failed", detail: "Malformed full CI result" };
			}
		} else {
			steps.push({ name: focused ? "Focused checks" : "Full CI", durationMs: Math.round(performance.now() - start),
				status: result.status === 0 && !required.length ? "passed" : "failed" });
		}
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
	if (revision(cwd) !== sha) return { isolated, status: result.status, kind: "changed" };
	if (result.status !== 0)
		return { isolated, status: result.status, kind: "failed", ...(result.signal ? { detail: result.signal } : {}) };
	if (!focused) {
		const current = steps.slice(first);
		const missing = required.filter(name => !current.some(step => step.name === name && step.status === "passed"));
		if (missing.length || current.some(step => step.status === "failed"))
			return { isolated, status: 0, kind: "failed", detail: missing.length
				? "Missing passing CI results for " + missing.join(", ") : "CI reported failed checks" };
	}
	return { isolated, status: 0, kind: "passed" };
}

export function verifyCandidate({ env, revision, sha, plan, steps = [], reuse = [], state, versions }) {
	const source = realpathSync(process.cwd());
	const cleanEnv = gitEnv(env);
	const root = executeGit(source, cleanEnv, ["rev-parse", "--show-toplevel"]);
	const head = executeGit(source, cleanEnv, ["rev-parse", "--verify", "HEAD"]);
	if (root.status !== 0 || head.status !== 0 || realpathSync(root.stdout.toString("utf8").trimEnd()) !== source)
		return runCheck(source, cleanEnv, revision, sha, false, plan, steps, [], state?.verificationBase, state?.adoptionBaseline);

	const parent = realpathSync(mkdtempSync(join(tmpdir(), "broccoli-verify-")));
	const target = join(parent, "candidate");
	let added = false;
	try {
		requiredGit(source, cleanEnv, ["worktree", "add", "--detach", "--no-checkout", target, head.stdout.toString("utf8").trim()]);
		added = true;
		const inputs = copyCandidate(source, target, cleanEnv);
		if (revision(target) !== sha)
			return { isolated: true, status: null, kind: "changed", detail: "Candidate changed while preparing the worktree" };
		const checkEnv = { ...cleanEnv };
		delete checkEnv.INIT_CWD;
		delete checkEnv.npm_config_local_prefix;
		if (checkEnv.PATH) checkEnv.PATH = checkEnv.PATH.split(delimiter)
			.filter(path => !within(resolve(source, path), join(source, "node_modules"))).join(delimiter);
		const preflightStart = performance.now();
		try { candidateInputs(source, target, checkEnv, inputs); }
		catch (error) {
			steps.push({ name: "Candidate preflight", durationMs: Math.round(performance.now() - preflightStart), status: "failed" });
			return { isolated: true, status: null, kind: "preflight", detail: error.message };
		}
		const pkg = manifest(target);
		const adopted = adoptionFor(target, checkEnv, state?.verificationBase, state?.adoptionBaseline);
		if (!adopted) {
			const started = performance.now();
			try { evidencePreflight(target, pkg, inputs, plan, checkEnv.BROCCOLI_SCENARIO_ID); }
			catch (error) {
				steps.push({ name: "Evidence preflight", durationMs: Math.round(performance.now() - started), status: "failed" });
				return { isolated: true, status: null, kind: "preflight", detail: error.message };
			}
		}
		if (adopted?.manager === "python") checkEnv.PYTHONDONTWRITEBYTECODE = "1";
		const npm = pkg.packageManager?.startsWith("npm@");
		const lock = name => existsSync(join(target, name));
		const installCommand = adopted ? {
			npm: lock("package-lock.json") || lock("npm-shrinkwrap.json") ? ["npm", "ci", "--no-audit", "--no-fund"] : null,
			pnpm: lock("pnpm-lock.yaml") ? ["pnpm", "install", "--frozen-lockfile"] : null,
			yarn: lock("yarn.lock") ? ["yarn", "install", /^yarn@1\./.test(pkg.packageManager) ||
				readFileSync(join(target, "yarn.lock"), "utf8").startsWith("# yarn lockfile v1")
				? "--frozen-lockfile" : "--immutable"] : null,
			bun: lock("bun.lock") || lock("bun.lockb") ? ["bun", "install", "--frozen-lockfile"] : null,
		}[adopted.manager] : npm ? ["npm", "ci", "--no-audit", "--no-fund"]
			: lock("pnpm-lock.yaml") ? ["pnpm", "install", "--frozen-lockfile"] : null;
		if (installCommand) {
			const started = performance.now();
			const [exe, ...args] = installCommand;
			const install = spawnSync(exe, args, {
				cwd: target, env: checkEnv, stdio: "inherit",
			});
			steps.push({ name: "Frozen install", durationMs: Math.round(performance.now() - started),
				status: install.status === 0 ? "passed" : "failed" });
			if (install.status !== 0)
				return { isolated: true, status: install.status, kind: "isolation", detail: "Frozen dependency install failed" };
		}
		if (revision(target) !== sha)
			return { isolated: true, status: null, kind: "changed", detail: "Dependency setup changed the candidate" };
		const run = env => runCheck(target, env, revision, sha, true, plan, steps, reuse, state?.verificationBase, state?.adoptionBaseline);
		return plan?.project === "product"
			? withCargoCache({ source, candidate: target, env: checkEnv, state, versions }, run)
			: run(checkEnv);
	} catch (error) {
		return { isolated: true, status: null, kind: "isolation", detail: error.message };
	} finally {
		if (added && executeGit(source, cleanEnv, ["worktree", "remove", "--force", target]).status !== 0)
			return { isolated: true, status: null, kind: "isolation", detail: "Could not remove temporary worktree at " + target };
		rmSync(parent, { recursive: true, force: true });
	}
}
