import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { once } from "node:events";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

// Run in the disposable generated project, using its pinned Playwright.
export async function verifyDashboard(cwd) {
	const { chromium, expect } = createRequire(join(cwd, "package.json"))(
		"@playwright/test",
	);
	const { dashboard } = await import(
		pathToFileURL(join(cwd, ".agents/scripts/dashboard.mjs"))
	);
	const run = (...args) =>
		execFileSync(process.execPath, [".agents/scripts/workflow.mjs", ...args], {
			cwd,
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
		run("start", "one", "feature", "First project");
		await expect(page.locator("#summary h2")).toHaveText("First project");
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
		for (const width of [1440, 1280, 1024, 865, 768, 390, 320]) {
			await page.setViewportSize({ width, height: 844 });
			await status.scrollIntoViewIfNeeded();
			assert.ok(
				await page.evaluate(
					() => document.documentElement.scrollWidth <= innerWidth,
				),
				"overflow at " + width,
			);
			const segments = await status.getByRole("radio").all();
			for (const segment of segments) await expect(segment).toBeInViewport();
			assert.ok(
				await status.evaluate(
					(group) =>
						group.getBoundingClientRect().bottom <=
							document.querySelector("main").getBoundingClientRect().top ||
						group.getBoundingClientRect().right <=
							document.querySelector("main").getBoundingClientRect().left,
				),
			);
		}
		const picker = page.getByRole("button", { name: "Select task" });
		await picker.press("Enter");
		await expect(link).toBeVisible();
		await link.press("Enter");
		await expect(picker).toBeFocused();
		await all.focus();
		await page.route("**/api/tasks", (route) => route.abort());
		await expect(page.locator("#connection")).toContainText("Disconnected");
		await expect(page.locator("#crew article")).toHaveCount(2);
		run("block", "two", "Waiting for data");
		await page.unroute("**/api/tasks");
		await expect(page.locator("#summary")).toContainText("Waiting for data");
		await expect(all).toBeFocused();
		await page.keyboard.press("ArrowRight");
		await expect(active).toBeChecked();
		await expect(active).toBeFocused();
		await expect(page.locator("#summary h2")).toHaveText("First project");
		await page.getByRole("searchbox").fill("no-such-task");
		await expect(page.locator("#empty")).toContainText("No matching tasks");
		await page.getByRole("button", { name: "Reset filters" }).press("Enter");
		await expect(page.getByRole("searchbox")).toBeFocused();
		await expect(all).toBeChecked();
		assert.deepEqual(await page.evaluate(() => window.motion), []);
		assert.deepEqual(errors, []);
		console.log("Dashboard OK · live updates, keyboard, mobile, recovery");
	} finally {
		await browser?.close();
		server.close();
		process.chdir(prev);
	}
}
