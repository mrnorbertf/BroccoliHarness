import { verifyDashboard } from "./dashboard.browser.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const dir = mkdtempSync(join(tmpdir(), "broccoli-bootstrap-"));
const cwd = join(dir, "pilot");
try {
	execFileSync(
		process.execPath,
		[
			"scripts/broccoli.mjs",
			"create",
			"--config",
			"examples/reading-list.yaml",
			"--out",
			cwd,
		],
		{ stdio: "inherit" },
	);
	function pnpm(...args) {
		execFileSync("pnpm", args, { cwd, stdio: "inherit" });
	}
	pnpm("preflight");
	pnpm("setup");
	pnpm("roadmap", "check");
	pnpm("roadmap", "next");
	pnpm("feedback", "report");
	pnpm("feedback", "review");
	pnpm("roles:check");
	pnpm("workflow","roles","verify","api,web");
	const { default: config } = await import(
		pathToFileURL(join(cwd, "playwright.config.ts"))
	);
	assert.equal(config.use.browserName, "chromium");
	assert.equal(config.use.headless, true);
	assert.equal(config.use.channel, undefined);
	assert.equal(config.use.connectOptions, undefined);
	assert.equal(config.use.launchOptions?.executablePath, undefined);
	assert.equal(config.use.storageState, undefined);
	pnpm("exec", "playwright", "install", "--only-shell", "chromium");
	const captures = process.env.BROCCOLI_EVIDENCE_DIR || mkdtempSync(join(dir, "captures-"));
	execFileSync("pnpm", ["check:ci"], {
		cwd, stdio: "inherit", env: { ...process.env, BROCCOLI_EVIDENCE_DIR: captures },
	});
	for (const width of [390, 1440]) {
		for (const step of [1, 2, 3, 4]) {
			const base = join(captures, `health-${width}-${step}-try-1`);
			const png = readFileSync(base + ".png");
			assert.equal(png.toString("ascii", 1, 4), "PNG");
			assert.equal(png.readUInt32BE(16), width);
			const note = JSON.parse(readFileSync(base + ".json", "utf8"));
			assert.ok(note.action.includes(String(width)) && note.expected && note.observed);
		}
	}
	await verifyDashboard(cwd);
	const report = execFileSync("pnpm", ["feedback", "report"], { cwd, encoding: "utf8" });
	assert.match(report, /workflow\.block/);
	pnpm("feedback", "export");
	const feedback = resolve("scripts/feedback.mjs");
	const snapshot = join(cwd, ".work/feedback-export.json");
	execFileSync(process.execPath, [feedback, "import", snapshot, "--slot", "1"], { cwd: dir });
	const review = execFileSync(process.execPath, [feedback, "review"], { cwd: dir, encoding: "utf8" });
	assert.match(review, /Imported feedback[\s\S]*workflow\.block/);
	// Adopt the existing slot, then collect the journal without a project-side export.
	execFileSync(process.execPath, [feedback, "connect", cwd, "--slot", "1"], { cwd: dir });
	const before = readFileSync(snapshot, "utf8");
	pnpm("feedback", "add", "two", "correction", "example.note", "Private fixture note",
		"--cause", "Private fixture cause", "--proposal", "Private fixture proposal");
	execFileSync(process.execPath, [feedback, "collect"], { cwd: dir });
	assert.equal(readFileSync(snapshot, "utf8"), before);
	const collected = readFileSync(join(dir, ".work/feedback-imports/1.json"), "utf8");
	assert.match(collected, /note\.correction/);
	assert.doesNotMatch(collected, /Private fixture|example\.note/);
} finally {
	rmSync(dir, { recursive: true, force: true });
}
