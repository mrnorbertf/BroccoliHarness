import { spawn, spawnSync } from "node:child_process";
import { appendFileSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { affectedBatches, cheapLane, checkBatches, moduleScript, mustRun, validateChecks } from "./check-inventory.mjs";
import { testResults } from "./test-results.mjs";

// Inspect only server output. A test title may describe a deliberate failure.
// Keep a fixed diagnostic instead of persisting arbitrary backend log contents.
function serverFailure(line) {
	const text = line.replace(/\x1b\[[\d;]*m/g, "").trimStart();
	if (!text.startsWith("[WebServer]")) return;
	if (/\bpanic(?:ked)?\b/i.test(text)) return "Playwright server panic";
	if (/\b(?:unhandled(?:[ _-]?promise)?[ _-]?(?:error|exception|rejection)|uncaught[ _-]?(?:error|exception)|fatal[ _-]?error)\b/i.test(text))
		return "Playwright server unhandled error";
	if (/\brecover(?:y|ing|ed)\b/i.test(text)) {
		const count = /\bfailed["']?\s*[:=]\s*["']?([1-9]\d*)/i.exec(text)?.[1];
		if (count) return "Playwright server recovery failed count " + count.slice(0, 12);
	}
}

function execute(step, cwd, env, scenarioId) {
	if (step.check) {
		try { step.check(); return { passed: true }; }
		catch (error) { console.error(error.message); return { passed: false }; }
	}
	return new Promise(done => {
		const results = testResults(step, cwd, env, scenarioId);
		const browser = step.testRunner === "playwright";
		const collect = browser || step.requireUnittest || Boolean(env.BROCCOLI_EVIDENCE_DIR);
		const child = spawn(results?.command ?? step.file, results?.args ?? step.args, {
			cwd, env: results?.env ?? env, stdio: collect ? ["inherit","pipe","pipe"] : results?.pipe ? ["inherit", "pipe", "inherit"] : "inherit",
		});
		if (results?.pipe) results.observe(child.stdout);
		let failure;
		if (browser) {
			for (const input of [child.stdout, child.stderr]) {
				const lines = createInterface({ input, crlfDelay: Infinity });
				lines.on("line", line => { failure ??= serverFailure(line); });
			}
		}
		let unittestCount;
		if (step.requireUnittest) {
			const lines = createInterface({ input: child.stderr, crlfDelay: Infinity });
			lines.on("line", line => {
				const match = /^Ran (\d+) tests? in /.exec(line);
				if (match) unittestCount = Number(match[1]);
			});
		}
		let tail = "";
		if (collect) {
			if (!results?.pipe) child.stdout.pipe(process.stdout, { end: false });
			child.stderr.pipe(process.stderr, { end: false });
			const remember = chunk => { tail = (tail + chunk).slice(-4096); };
			child.stdout.on("data", remember);
			child.stderr.on("data", remember);
		}
		child.once("error", error => console.error(error.message));
		child.once("close", status => {
			if (status === 0 && (step.requireUnittest && !unittestCount ||
				results?.hasPassingTests && !results.hasPassingTests()))
				failure = "Native test command did not report a passing test";
			const passed = status === 0 && !failure;
			if (failure) console.error(failure);
			// Only retain bounded diagnostic lines, never the full subprocess log.
			const diagnostic = failure || !passed && tail.split(/\r?\n/).filter(line =>
				/expected|received|assert|error|failed|✖/i.test(line) &&
				!/password|secret|token|authorization|bearer|api[-_]?key|cookie|:\/\//i.test(line))
				.slice(-8).join("\n").slice(0, 1000);
			done({ passed, diagnostic, ...(results && { passedTests: results.finish(passed) }) });
		});
	});
}

async function executeWithFixtures(step, cwd, env, scenarioId) {
	if (!moduleScript(step)) return execute(step, cwd, env, scenarioId);
	const dir = mkdtempSync(join(tmpdir(), "broccoli-module-fixture-"));
	try {
		return await execute(step, cwd, { ...env, BROCCOLI_FIXTURE_DIR: realpathSync(dir) }, scenarioId);
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
}

async function runBatches(batches, cwd, env, onStep, reuse = []) {
	// A prior failure can change order only within a batch. Preserve serial lanes.
	const priority = new Set((env.BROCCOLI_FAILED_CHECKS ?? "").split(","));
	const failed = lane => lane.some(step => priority.has(step.name));
	// Publish prior evidence even when the first retried lane fails again.
	// Always recreate build artifacts in the new checkout before Playwright.
	const pending = step => {
		if (mustRun(step) || !reuse.includes(step.name)) return true;
		onStep({ name: step.name, status: "reused" });
		return false;
	};
	const ordered = batches.flatMap(batch => {
		const lanes = batch.map(lane => lane.filter(pending)).filter(lane => lane.length);
		// Only cheap failures warrant a barrier. Start failed suites and builds
		// first, then launch their independent peers without waiting.
		const retry = lanes.filter(failed);
		return [retry.filter(cheapLane), [...retry.filter(lane => !cheapLane(lane)), ...lanes.filter(lane => !failed(lane))]];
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
				const { passed, passedTests, diagnostic } = await executeWithFixtures(step, cwd, childEnv, env.BROCCOLI_SCENARIO_ID);
				const durationMs = Math.round(performance.now() - started);
				onStep({ name: step.name, durationMs, status: passed ? "passed" : "failed",
					...(diagnostic && { diagnostic }), ...(passedTests?.length && { passedTests }) });
				if (!passed) return false;
			}
			return true;
		}));
		if (results.includes(false)) return false;
	}
	return true;
}

export async function runChecks({
	cwd = process.cwd(), env = process.env, project, groups, mode = "focused", reuse, onStep = () => {},
}) {
	if (mode === "affected") {
		if (project !== "product" || groups?.length !== 1)
			throw new Error("Usage: check-runner product affected <base commit SHA>");
		validateChecks(cwd);
		const { comparePaths } = await import("./verification-plan.mjs");
		const { batches, explanation } = affectedBatches(cwd, env, comparePaths(cwd, groups[0], env));
		for (const line of explanation) console.log(line);
		return runBatches(batches, cwd, env, onStep);
	}
	const batches = checkBatches(project, mode, groups, cwd, env);
	return runBatches(batches, cwd, env, onStep, mode === "focused" ? reuse : []);
}

// A 0.7 lead verifying the upgrade commit expects the old gate identifier.
// Only the wire label changes. The command always validates linked artifacts.
function artifactLabel() {
	if (process.env.BROCCOLI_EVIDENCE_VERSION) return "Artifacts";
	const result = spawnSync("git", ["show", "HEAD:package.json"], { encoding: "utf8" });
	if (result.status !== 0) return "Artifacts";
	const pkg = JSON.parse(result.stdout);
	if (!pkg.scripts?.["spec:validate"] || pkg.scripts["artifacts:validate"]) return "Artifacts";
	return pkg.packageManager?.startsWith("npm@") ? "spec:validate" : "OpenSpec";
}

if (import.meta.main ?? (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)) {
	const [project, mode, ...groups] = process.argv.slice(2);
	try {
		if (!mode || (groups.length && ["check", "ci"].includes(mode)))
			throw new Error("Usage: check-runner.mjs <harness|product> <check|ci|focused|quick|module|affected> [groups...]");
		const timingFile = process.env.BROCCOLI_CHECK_TIMINGS_FILE;
		const passed = await runChecks({
			project, mode, groups,
			onStep: step => {
				if (!timingFile) return;
				const event = step.name === "Artifacts" ? { ...step, name: artifactLabel() } : step;
				appendFileSync(timingFile, JSON.stringify(event) + "\n", { mode: 0o600 });
			},
		});
		process.exitCode = passed ? 0 : 1;
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
