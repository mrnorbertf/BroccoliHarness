import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { once } from "node:events";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

// Run in the disposable generated project, using its pinned Playwright.
export async function verifyDashboard(cwd) {
	const require = createRequire(join(cwd, "package.json"));
	const { chromium, expect } = require("@playwright/test");
	const { parse, stringify } = require("yaml");
	const { dashboard } = await import(
		pathToFileURL(join(cwd, ".agents/scripts/dashboard.mjs"))
	);
	const run = (...args) =>
		execFileSync(process.execPath, [".agents/scripts/workflow.mjs", ...args], {
			cwd,
			env: { ...process.env, CODEX_THREAD_ID: "synthetic-chat" },
		});
	const observe = (event) =>
		execFileSync(process.execPath, [".agents/scripts/codex-hook.mjs"], {
			cwd,
			input: JSON.stringify({ session_id: "synthetic-chat", ...event }),
		});
	const prev = process.cwd();
	process.chdir(cwd);
	const server = dashboard().listen(0, "127.0.0.1");
	let browser;
	try {
		await once(server, "listening");
		browser = await chromium.launch({ headless: true });
		const page = await browser.newPage();
		const errors = [];
		page.on("pageerror", (e) => errors.push(e.message));
		page.on("console", (m) => {
			if (m.type() === "error" && !m.text().includes("net::ERR_FAILED"))
				errors.push(m.text());
		});
		await page.emulateMedia({ reducedMotion: "no-preference" });
		await page.addInitScript(() => {
			window.motion = [];
			document.addEventListener("animationstart", (event) =>
				window.motion.push(event.animationName),
			);
		});
		await page.goto("http://127.0.0.1:" + server.address().port);
		await expect(page).toHaveTitle(/BroccoliHarness/);
		await expect(page.locator("#empty")).toContainText("No tasks yet");
		const theme = (name) =>
			page.getByRole("button", { name: "Switch to " + name + " theme" });
		const background = () =>
			page
				.locator(".monitor")
				.evaluate((el) => getComputedStyle(el).backgroundColor);
		await expect(theme("dark")).toBeVisible();
		const initial = await background();
		await theme("dark").press("Enter");
		await expect(theme("light")).toBeFocused();
		assert.notEqual(await background(), initial);
		await page.reload();
		await expect(theme("light")).toBeVisible();
		await theme("light").press("Space");
		assert.equal(await background(), initial);
		run("start", "one", "feature", "First project");
		await expect(page.locator("#summary h1")).toHaveText("First project");
		run("work", "one", "lead", "lead", "Read the request");
		observe({ hook_event_name: "PreToolUse", tool_name: "Bash", model: "gpt-6" });
		run("finish", "one", "lead", "Checked scope");
		run("pass", "one", "Scope confirmed");
		run("pass", "one", "Requirements confirmed");
		run("pass", "one", "Layout ready");
		observe({
			hook_event_name: "SubagentStart", agent_id: "api",
			agent_type: "broccoli_implementer", model: "gpt-6-luna",
		});
		run("work", "one", "api", "implementer", "Verify retry behavior");
		run("work", "one", "web", "implementer", "Check focus recovery");
		await page.setViewportSize({ width: 1280, height: 800 });
		await expect(page.locator("#crew article")).toHaveCount(2);
		await expect(page.locator('[aria-current="step"]')).toBeInViewport();
		await expect(
			page.getByText("Check focus recovery", { exact: false }),
		).toHaveCount(1);
		await expect(
			page.locator('[aria-current="step"] #crew article').last(),
		).toBeInViewport({ ratio: 1 });
		const firstStage = page.locator(".step").first();
		await expect(firstStage).toContainText("Main chat 1");
		await expect(firstStage).toContainText("gpt-6");
		await expect(page.locator("#crew")).toContainText("Launch confirmed by Codex");
		await expect(page.locator("#crew")).toContainText("Launch unconfirmed");
		await expect(page.locator("#crew")).toContainText("Model unknown");
		await expect(page.locator("#crew")).toContainText("gpt-6-luna");
		await expect(page.locator("#summary")).toContainText("1 of 2 subagent IDs confirmed");
		const activity = page.getByRole("button", {
			name: "Activity",
			exact: true,
		});
		const workflow = page.getByRole("button", {
			name: "Workflow",
			exact: true,
		});
		await activity.press("Enter");
		await expect(page.locator("#events li").first()).toContainText(
			"Check focus recovery",
		);
		await expect(page.locator("#events li").first()).toBeInViewport({
			ratio: 1,
		});
		run("start", "two", "research", "Second project", "--mode", "team");
		run("pass", "two", "scope");
		run("work", "two", "ann", "analyst", "Collecting data");
		run("work", "two", "bob", "reviewer", "Checking <img src=x>");
		const link = page.getByRole("link", { name: /Second/ });
		await link.focus();
		await page.keyboard.press("Enter");
		await expect(page.locator("#crew article")).toHaveCount(2);
		await expect(page.locator("#crew img")).toHaveCount(0);
		await expect(page.locator('[aria-current="step"]')).toContainText(
			"Data collection",
		);
		run("finish", "two", "ann", "Sources verified");
		await expect(page.locator("#crew")).toContainText("Sources verified");
		await expect(page.locator("#crew")).toContainText("In progress");
		await expect
			.poll(() => page.evaluate(() => window.motion))
			.toEqual(expect.arrayContaining(["enter", "settle"]));
		const status = page.getByRole("radiogroup", { name: "Task status" });
		const all = status.getByRole("radio", { name: "All" });
		const active = status.getByRole("radio", { name: "In progress" });
		await activity.press("Space");
		const source = page.getByRole("radiogroup", { name: "Event source" });
		await source.getByRole("radio", { name: "Codex" }).click();
		await expect(page.getByText("No events yet")).toBeVisible();
		await page.keyboard.press("ArrowLeft");
		await expect(source.getByRole("radio", { name: "Workflow" })).toBeChecked();
		await expect(page.locator("#events li").first()).toContainText(
			"Sources verified",
		);
		await page.emulateMedia({ reducedMotion: "reduce" });
		await page.evaluate(() => {
			window.motion = [];
		});
		const picker = page.getByRole("button", { name: "Toggle tasks" });
		const search = page.getByRole("searchbox");
		const filter = page.getByRole("button", { name: "Filter tasks" });
		const fits = async (width) =>
			assert.ok(
				await page.evaluate(
					() => document.documentElement.scrollWidth <= innerWidth,
				),
				"overflow at " + width,
			);
		for (const width of [1440, 1280, 1024, 865, 768, 390, 320]) {
			await page.setViewportSize({ width, height: 844 });
			await fits(width);
			await workflow.press("Enter");
			await expect(page.locator("#crew article")).toHaveCount(2);
			await fits(width);
			await activity.press("Enter");
		}
		await workflow.press("Enter");
		await picker.press("Enter");
		await expect(search).toBeFocused();
		await expect(link).toBeVisible();
		await link.press("Enter");
		await expect(picker).toBeFocused();
		await page.route("**/api/tasks", (route) => route.abort());
		await expect(page.locator("#connection")).toContainText("Disconnected");
		for (const width of [390, 320]) {
			await page.setViewportSize({ width, height: 844 });
			const titleLines = await page.locator("header .left").evaluate((header) => {
				const title = [...header.childNodes].find(
					(node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() === "Tasks",
				);
				if (!title) return 0;
				const range = document.createRange();
				range.selectNodeContents(title);
				return range.getClientRects().length;
			});
			assert.equal(titleLines, 1, "Tasks should fit on one line when offline at " + width);
			await fits(width);
		}
		await expect(page.locator("#crew article")).toHaveCount(2);
		run("block", "two", "Waiting for data");
		await page.unroute("**/api/tasks");
		await expect(page.locator("#summary")).toContainText("Waiting for data");
		await expect(page.locator(".step.blocked")).toContainText("Launch unconfirmed");
		assert.ok(
			await page.evaluate(
				() => document.documentElement.scrollWidth <= innerWidth,
			),
		);
		await expect(picker).toBeFocused();
		await page.keyboard.press("/");
		await expect(search).toBeFocused();
		await filter.press("Enter");
		await all.focus();
		await page.keyboard.press("ArrowRight");
		await expect(active).toBeChecked();
		await expect(active).toBeFocused();
		await expect(link).toHaveCount(0);
		await fits(320);
		await page.keyboard.press("Escape");
		await expect(picker).toBeFocused();
		await expect(page.locator("#summary h1")).toHaveText("First project");
		await picker.press("Enter");
		await search.fill("no-such-task");
		await expect(page.getByText("No matching tasks")).toBeVisible();
		await page.getByRole("button", { name: "Reset filters" }).press("Enter");
		await expect(search).toBeFocused();
		await expect(all).toBeChecked();
		await expect(link).toBeVisible();
		await link.press("Enter");
		await expect(page.locator("#summary h1")).toHaveText("Second project");
		assert.deepEqual(await page.evaluate(() => window.motion), []);
		await page.addInitScript(() => {
			Object.defineProperty(window, "localStorage", {
				get() {
					throw new DOMException("Storage unavailable", "SecurityError");
				},
			});
		});
		await page.reload();
		await expect(page.locator("#summary h1")).toBeVisible();
		await theme("dark").press("Enter");
		await expect(theme("light")).toBeFocused();
		await expect(page.locator("#summary h1")).toBeVisible();
		run("finish", "one", "api", "API checked");
		run("finish", "one", "web", "Focus checked");
		run("pass", "one", "Candidate ready");
		const recordAttempt = (failed) => {
			// Exercise the generated server's real checkpoint path with synthetic timing data.
			const file = ".work/one.yaml";
			const state = parse(readFileSync(file, "utf8"));
			state.status = failed ? "blocked" : "active";
			state.stage = failed ? "verify" : "deliver";
			state.history.push({
				at: new Date().toISOString(),
				stage: "verify", action: "verify", status: state.status,
				result: failed ? "Retry the browser" : "Checks passed",
				verification: {
					...(failed ? {} : { sourceDurationMs: 61000 }),
					level: "focused", reason: "Web files changed", durationMs: failed ? 1500 : 200,
					steps: [
						{ name: "Types", status: failed ? "passed" : "reused", durationMs: failed ? 800 : 0 },
						{ name: "Browser smoke", status: failed ? "failed" : "passed", durationMs: 180 },
					],
				},
			});
			writeFileSync(file, stringify(state));
		};
		recordAttempt(true);
		await picker.press("Enter");
		await page.getByRole("link", { name: /First project/ }).press("Enter");
		const stages = page.getByRole("list", { name: "Stages" });
		const timing = stages.getByText("Verification timing", { exact: false });
		const steps = stages.getByRole("list", { name: "Verification steps" });
		await expect(stages).toContainText("Retry the browser");
		await expect(steps).toBeHidden();
		await timing.press("Enter");
		await expect(timing).toBeFocused();
		await expect(steps).toContainText("Failed");
		await fits(320);
		await page.setViewportSize({ width: 1280, height: 800 });
		await fits(1280);
		await page.emulateMedia({ reducedMotion: "reduce" });
		await page.evaluate(() => { window.motion = []; });
		run("resume", "one", "Browser ready to retry");
		recordAttempt(false);
		await expect(timing).toContainText("1 reused");
		await expect(stages.getByText("Original focused run · 1m 1s")).toBeVisible();
		await expect(timing).toBeFocused();
		await expect(steps).toContainText("Reused · 0 ms");
		await expect(stages).toContainText("Development stage elapsed");
		await expect(stages).toContainText("across 2 attempts");
		assert.deepEqual(await page.evaluate(() => window.motion), []);
		await activity.press("Enter");
		const earlier = page.getByRole("region", { name: "Activity" }).getByText("Verification timing · 2s", { exact: true });
		await earlier.press("Space");
		await expect(page.getByRole("list", { name: "Verification steps" })).toContainText("Failed");
		const { captureLegacy } = await import(
			pathToFileURL(join(cwd, ".agents/scripts/legacy.mjs"))
		);
		const revision = "e".repeat(40);
		const timestamp = new Date().toISOString();
		writeFileSync(".work/legacy-report.yaml", stringify({
			version: 1, change: "legacy-report", goal: "Historical report with incomplete visual review",
			route: "feature", mode: "solo", stage: "deliver", status: "done", revision, scope: ["ui"],
			history: [
				{ at: timestamp, stage: "verify", action: "verify", status: "active", revision,
					result: "Original test run passed", verification: {
						level: "full", steps: [{ name: "Checks", status: "passed" }],
					} },
				{ at: timestamp, stage: "deliver", action: "pass", status: "done", revision,
					result: "Delivered by earlier workflow" },
			],
		}));
		captureLegacy();
		run("start", "current-task", "feature", "Current project");
		for (const width of [390, 1280]) {
			await page.setViewportSize({ width, height: 844 });
			if (width === 390) await picker.press("Enter");
			const nav = page.getByRole("navigation", { name: "Tasks" });
			await expect(nav.getByRole("heading", { name: "Acceptance debt" })).toBeVisible();
			const debt = page.getByRole("radio", { name: "Acceptance debt" });
			if (!(await debt.count())) await filter.press("Enter");
			await all.focus();
			for (let step = 0; step < 4; step++) await page.keyboard.press("ArrowRight");
			await expect(debt).toBeFocused();
			await expect(debt).toBeChecked();
			await expect(nav.getByRole("link", { name: /Current project/ })).toHaveCount(0);
			const historical = nav.getByRole("link", { name: /Historical report/ });
			await expect(historical).toContainText("Missing visual review");
			await historical.press("Enter");
			await expect(page.getByRole("region", { name: "Acceptance debt" })).toContainText("Missing visual review");
			await expect(page.getByRole("list", { name: "Stages" })
				.locator("[aria-current=step]")).toContainText("Blocked Verification");
			if (width === 390) await expect(picker).toBeFocused();
			await fits(width);
			if (width === 390) await picker.press("Enter");
			await search.fill("unknown task");
			await expect(page.getByText("No matching tasks")).toBeVisible();
			await page.getByRole("button", { name: "Reset filters" }).press("Enter");
			await expect(all).toBeChecked();
			await expect(search).toBeFocused();
		}

		assert.deepEqual(errors, []);
		console.log("Dashboard OK · live updates, keyboard, mobile, recovery");
	} finally {
		await browser?.close();
		server.close();
		process.chdir(prev);
	}
}
