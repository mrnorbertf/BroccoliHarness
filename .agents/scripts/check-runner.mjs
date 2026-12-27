import { spawn, spawnSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { cheapLane, checkBatches, mustRun } from "./check-inventory.mjs";
import { testResults } from "./test-results.mjs";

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

export async function runChecks({
	cwd = process.cwd(), env = process.env, project, groups, mode = "focused", reuse, onStep = () => {},
}) {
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
			throw new Error("Usage: check-runner.mjs <harness|product> <check|ci|focused|quick> [groups...]");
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
