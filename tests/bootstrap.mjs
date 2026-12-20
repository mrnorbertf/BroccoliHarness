import { verifyDashboard } from "./dashboard.browser.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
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
	pnpm("setup");
	pnpm("roadmap", "check");
	pnpm("roadmap", "next");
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
	pnpm("check:ci");
	await verifyDashboard(cwd);
} finally {
	rmSync(dir, { recursive: true, force: true });
}
