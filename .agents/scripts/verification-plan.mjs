import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { lstatSync, readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { adoptionPath } from "./adopted.mjs";

export function comparePaths(cwd, base, affectedEnv) {
	if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(base)) return null;
	if (affectedEnv && (base.trim() !== base ||
		["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"].some(key => Object.hasOwn(affectedEnv, key))))
		return null;
	const git = (...args) => execFileSync("git", args, { cwd, env: affectedEnv, encoding: "utf8", stdio: "pipe" });
	try {
		if (realpathSync(git("rev-parse", "--show-toplevel").trimEnd()) !== realpathSync(cwd)) return null;
		git("merge-base", "--is-ancestor", base, "HEAD");
		if (affectedEnv && git("ls-files", "--unmerged", "-z")) return null;
		const diff = ["diff", "--name-only", "--no-renames", "-z"];
		const changes = [
			git(...diff, base, "HEAD", "--"),
			git(...diff, "--cached", "HEAD", "--"),
			git(...diff, "--", "."),
			git("ls-files", "--others", "--exclude-standard", "-z"),
		];
		const paths = [...new Set(changes.join("").split("\0").filter(Boolean))];
		// Avoid truncation or passing ambiguous paths to subprocesses.
		if (Buffer.byteLength(JSON.stringify(paths)) > 64000 || paths.some(name =>
			name.includes("\uFFFD") || lstatSync(join(cwd, name), { throwIfNoEntry: false })?.isSymbolicLink())) return null;
		// Check selection stays conservative across all layers. Scope evidence
		// uses the final files, since a local edit can undo an earlier commit.
		const candidate = changes[1] || changes[2]
			? (git(...diff, base, "--") + changes[3]).split("\0").filter(Boolean)
			: paths;
		const merged = Boolean(git("rev-list", "--merges", "-1", base + "..HEAD"));
		return { files: paths.sort(), candidate, merged };
	} catch { return null; }
}

// Narrow only the task evidence. Check selection always sees the original base.
// A unique shared ancestor also covers a base branch that has advanced again.
function attribution(cwd, base, state, composed) {
	const ref = state?.worktree?.base;
	if (!composed || !state?.worktree || base !== state.verificationBase)
		return { owned: composed };
	const uncertain = { owned: composed, full: "Uncertain task ancestry" };
	if (typeof ref !== "string" || !ref.startsWith("refs/heads/")) return uncertain;
	const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: "pipe" }).trim();
	try {
		git("check-ref-format", ref);
		const tip = git("show-ref", "--verify", "--hash", ref);
		const upstream = git("merge-base", "--all", tip, "HEAD");
		if (upstream === base) return { owned: composed };
		if (!/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(upstream)) return uncertain;
		git("merge-base", "--is-ancestor", base, upstream);
		const owned = comparePaths(cwd, upstream);
		// Merges already on the registered branch belong to upstream.
		if (!owned || owned.merged) return uncertain;
		return { owned, full: "Rebased candidate requires composed verification" };
	} catch { return uncertain; }
}

export function inheritedPaths(cwd, base) {
	const comparison = comparePaths(cwd, base);
	if (!comparison) return null;
	return Object.fromEntries(comparison.files.map(file => [file, fingerprint(cwd, [file])]));
}

export function changedPaths(cwd, base, state) {
	const { owned: comparison } = attribution(cwd, base, state, comparePaths(cwd, base));
	if (!comparison) return null;
	const inherited = state?.inheritedPaths;
	if (!inherited || comparison.merged || base !== state.verificationBase) return comparison.files;
	// Restoring an inherited edit to HEAD also changes the starting workspace.
	const remaining = new Set(Object.keys(inherited));
	const changed = comparison.files.filter(file =>
		!remaining.delete(file) || inherited[file] !== fingerprint(cwd, [file]));
	return [...changed, ...remaining].sort();
}

const full = reason => ({ level: "full", reason, groups: [] });
const sensitive = /auth|login|session|token|permission|access[-_]?control|rbac|security|secret|billing|payment|migrat|schema|contract|openapi|credential|password|crypto|policy|(?:^|\/)api[./]/i;

export function selectChecks(project, files) {
	if (!files?.length) return full("No reliable task diff");
	const groups = new Set();
	for (const file of files) {
		if (/^(README|CHANGELOG|ROADMAP|docs\/.+|changes\/[a-z][a-z0-9-]*\/(?:proposal|design|ux))\.md$/.test(file)) groups.add("docs");
		else if (sensitive.test(file)) return full("Sensitive or shared contract change");
		else if (project === "harness" && /^workspace\/(src\/|tests\/|[^/]+\.mjs$)/.test(file)
			&& /\.(?:mjs|jsx|css|html)$/.test(file)) groups.add("workspace");
		else if (project === "product" && /^apps\/web\/src\/.+\.(?:css|tsx?)$/.test(file)) {
			groups.add("web");
			groups.add("browser");
		} else if (project === "product" && /^apps\/backend\/src\/domain\/.+\.rs$/.test(file))
			groups.add("rust");
		else return full("Unmapped or cross-project change");
	}
	const selected = ["docs", "web", "rust", "workspace", "browser"].filter(group => groups.has(group));
	return { level: "focused", reason: "Changed areas — " + selected.join(", "), groups: selected };
}

// This forecast is descriptive only. Actual gates always come from planFor.
export function implementationPlan(state, cwd, details) {
	const id = state.change;
	const fixture = "Isolated task checkout";
	const criteria = state.scenarios?.length ? state.scenarios.map(criterion => ({
		criterion, check: "[" + id + "] " + criterion, fixture, evidence: "Passing scenario result",
		...details.get(criterion),
	})) : [{ criterion: state.goal || id, check: "Project checks", fixture, evidence: "Passing verification result" }];
	let project = "product";
	try {
		if (JSON.parse(readFileSync(join(cwd, "package.json"), "utf8")).name === "broccoli-harness")
			project = "harness";
	} catch { /* No package metadata in a new project. */ }
	let forecast = selectChecks(project, state.adaptive?.inputs?.files);
	if (state.legacyRecheck) forecast = full("Fresh verification of an existing historical outcome");
	else if (state.workflow) forecast = full("Workflow extension requires full verification");
	else if (state.recovery) forecast = full("Recovery requires isolated full CI");
	else if (state.roles?.includes("release") || /^release(?:-|$)/.test(id))
		forecast = full("Explicit full or release verification");
	else if (state.adaptive && state.inheritedPaths === null)
		forecast = full("Unavailable initial workspace comparison");
	else if (state.scope?.some(scope => ["api", "mcp", "ai"].includes(scope)))
		forecast = full("Contract or product agent scope");
	return { criteria, groups: forecast.level === "full" ? ["full"] : forecast.groups, reason: forecast.reason };
}

export function checkChanges(forecast, plan) {
	const selected = plan.level === "full" ? ["full"] : plan.groups;
	return {
		selected,
		added: selected.filter(group => !forecast.groups.includes(group)),
		removed: forecast.groups.filter(group => !selected.includes(group)),
		reason: plan.reason,
	};
}

const implementationScopes = new Set(["backend", "api", "async", "web", "vite", "ui", "e2e", "ai", "mcp"]);

function implementationFiles(comparison) {
	return comparison?.candidate.filter(file => !file.startsWith("changes/") &&
		!/[.](md|mdx|rst|adoc)$/i.test(file) &&
		(!file.startsWith("docs/") || /[.](html|css|[cm]?[jt]sx?)$/i.test(file)));
}

// A workspace writer can inherit uncommitted edits from a previous task.
// Compare contents, so editing that same file still counts as new work.
function fingerprint(cwd, files) {
	const hash = createHash("sha256");
	for (const file of files.sort()) {
		const path = join(cwd, file);
		const stat = lstatSync(path, { throwIfNoEntry: false });
		hash.update(JSON.stringify([file, stat?.mode, stat?.size]));
		if (stat?.isFile()) hash.update(readFileSync(path));
	}
	return hash.digest("hex");
}

export function implementationBaseline(cwd, base) {
	const files = implementationFiles(comparePaths(cwd, base));
	return files?.length ? fingerprint(cwd, files) : undefined;
}

export function standardProject(pkg) {
	const project = pkg?.name === "broccoli-harness" ? "harness" : "product";
	const cli = pkg?.scripts?.["check:ci"] === "sh .agents/cli/run.sh preflight --run check:ci:project";
	const runner = (cli ? "sh .agents/cli/run.sh check-runner " : "node .agents/scripts/check-runner.mjs ") + project;
	const prefix = project === "product" && pkg?.packageManager?.startsWith("npm@")
		? "" : "pnpm check:project && ";
	if (pkg?.scripts?.["check:ci:project"] === prefix + runner + " ci" &&
		pkg.scripts["check:project"] === runner + " check" &&
		(cli || pkg.scripts["check:ci"] === "node .agents/scripts/preflight.mjs --run check:ci:project")) return project;
}

export function planFor(state, cwd, force = false) {
	const config = join(cwd, "package.json");
	let pkg;
	try { pkg = JSON.parse(readFileSync(config, "utf8")); }
	catch { pkg = {}; }
	const comparison = comparePaths(cwd, state.verificationBase);
	const adopted = state.adoptionBaseline || lstatSync(join(cwd, adoptionPath), { throwIfNoEntry: false }) ||
		comparison?.files.includes(adoptionPath);
	const project = adopted ? "adopted" : pkg?.name === "broccoli-harness" ? "harness" : "product";
	const { owned, full: ancestry } = attribution(cwd, state.verificationBase, state, comparison);
	const files = comparison?.files;
	let plan = selectChecks(project, files);
	if (state.legacyRecheck) plan = full("Fresh verification of an existing historical outcome");
	else if (adopted) plan = full("Existing project native checks");
	else if (force || state.roles?.includes("release") || /^release(?:-|$)/.test(state.change))
		plan = full("Explicit full or release verification");
	else if (state.adaptive && state.inheritedPaths === null)
		plan = full("Unavailable initial workspace comparison");
	else if (ancestry) plan = full(ancestry);
	else if (comparison?.merged)
		plan = full("Merged history requires composed verification");
	else if (!standardProject(pkg))
		plan = full("Legacy or custom check commands");
	else if (state.scope?.some(scope => ["api", "mcp", "ai"].includes(scope)))
		plan = full("Contract or product agent scope");
	// An unknown comparison still takes the legacy full-CI path. A known
	// empty diff or planning-only change contradicts declared application work.
	const implementation = implementationFiles(owned);
	const declared = state.scope?.some(scope => implementationScopes.has(scope));
	const inherited = implementation && (state.inheritedPaths
		? implementation.every(file => state.inheritedPaths[file] === fingerprint(cwd, [file]))
		: state.implementationBaseline && state.implementationBaseline === fingerprint(cwd, implementation));
	// A delivered legacy outcome may already be in HEAD. Require a fresh
	// passing scenario for declared application scopes even on an empty diff.
	const missingImplementation = !state.legacyRecheck && implementation && declared && (!implementation.length || inherited);
	// An existing checkpoint without scenarios keeps its previous contract.
	const application = declared || (!inherited && implementation?.some(file => /^(apps|e2e|workspace)\//.test(file)));
	if (state.scenarios && (state.scenarios.length || application)) plan.scenarios = state.scenarios;
	return { ...plan, project, files: files ?? [], missingImplementation: Boolean(missingImplementation) };
}
