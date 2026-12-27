// In the disposable product, run just the candidate's Node tests with the shipped reporter.
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { testResults } from "./.agents/scripts/test-results.mjs";

const start = performance.now();
const run = testResults({ testRunner: "node" }, process.cwd(), process.env, process.env.BROCCOLI_SCENARIO_ID);
delete run.env.NODE_TEST_CONTEXT;
let passed = false;
try {
	execFileSync(run.command, run.args, { env: run.env, stdio: "inherit" });
	passed = true;
} finally {
	const passedTests = run.finish(passed);
	appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({
		name: "Title tests", durationMs: Math.round(performance.now() - start),
		status: passed ? "passed" : "failed", passedTests,
	}) + "\n");
}
