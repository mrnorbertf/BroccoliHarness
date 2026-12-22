// Opt-in control for mode-evals. Only the coordinator sees the grader.
import { mkdtempSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { isAbsolute, join } from "node:path";
import { pathToFileURL } from "node:url";
import { copyFiles, hash, model, prepareInputs, session, verdict } from "./mode-evals.mjs";

async function plain(path, task) {
	const start = performance.now();
	const row = { task, mode: "plain", model, effort: "low", status: "failed", sessions: [], checks: {}, costUsd: null };
	const dir = realpathSync(mkdtempSync(join(tmpdir(), "plain-eval-")));
	let step = "setup";
	try {
		const grader = () => hash(readFileSync(path, "utf8"));
		row.grader = grader();
		const { source, spec, common } = prepareInputs(dir, await import(pathToFileURL(path)), task, row);
		function check() {
			const snapshot = mkdtempSync(join(dir, "check-"));
			copyFiles(source, snapshot, spec.files);
			if (grader() !== row.grader) throw Error("Changed grader");
			return spec.check(snapshot);
		}
		step = "baseline";
		const red = check();
		if (red.ok !== false || red.status !== 1 || red.passed !== 0 || !Number.isSafeInteger(red.failed) ||
			red.failed < 1 || (spec.count !== undefined && spec.count !== red.failed)) throw Error("Invalid baseline");
		row.checks.baseline = red.failed;
		let instruction = "Edit the listed files now. Make the smallest complete fix.";
		for (let attempt = 0; attempt < 2; attempt++) {
			step = "session";
			const record = { stage: "implement", usage: null };
			row.sessions.push(record);
			const note = session(source, common + "\n" + instruction, record);
			if (verdict(record.stage, note, record)) {
				record.ok = false;
				step = "declined";
				throw Error("Declined");
			}
			step = "candidate";
			const { ok, status, passed, failed } = check();
			if (ok === true && status === 0 && passed === red.failed && failed === 0) {
				row.checks.passed = passed;
				row.status = "done";
				return row;
			}
			if (ok !== false || status !== 1 || !Number.isSafeInteger(passed) || passed < 0 ||
				!Number.isSafeInteger(failed) || failed < 1 || passed + failed !== red.failed)
				throw Error("Invalid candidate check");
			record.failed = failed;
			instruction = failed + " of " + red.failed + " checks failed. Correct the listed files now.";
		}
		row.checks.passed = red.failed - row.sessions.at(-1).failed;
		row.reason = "defect";
	} catch {
		row.reason = step;
	} finally {
		row.elapsedMs = Math.round(performance.now() - start);
		rmSync(dir, { recursive: true, force: true });
	}
	return row;
}

if (import.meta.main) {
	const [path, task, ...extra] = process.argv.slice(2);
	if (!path || !isAbsolute(path) || !task || !/^[a-z][a-z0-9-]*$/.test(task) || extra.length)
		throw Error("Usage: node scripts/plain-evals.mjs ABSOLUTE_FIXTURE TASK");
	console.log(JSON.stringify(await plain(path, task)));
}
