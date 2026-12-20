// Build first with pnpm exec vite build workspace/src. Then run
// node workspace/tests/ui.browser.mjs /path/to/a/generated/project-with-playwright
import assert from "node:assert/strict";
import { once } from "node:events";
import { server } from "../server.mjs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const fixture = () => ({
	project: "/tmp/test/reading-list",
	version: "0.4.0",
	revision: "snapshot-1",
	agent: "Demo",
	paused: false,
	limit: 1,
	canWrite: true,
	budgetMinutes: 30,
	tasks: [
		["save-books", "Сохранение книг через меню библиотеки", "backlog"],
		["search-library", "Find books by author", "running"],
		["report-usage", "Export reading history", "review"],
		["view-stats", "Summarize the last month", "waiting"],
		["restore-books", "Restore archived books", "blocked"],
		["import-books", "Import bookmarks", "failed"],
		["read-paper", "A".repeat(190), "done"],
	].map(([id, title, state]) => ({
		id,
		title,
		state,
		version: 1,
		section: state === "done" ? "Done" : "Next",
		eligible: state === "backlog",
		after: state === "waiting" ? ["save-books"] : [],
		waiting: state === "waiting" ? ["save-books"] : [],
		brief: title,
		stage: state === "running" ? "implement" : "",
		route: "feature",
		mode: "solo",
		messages:
			state === "running"
				? [
						{
							id: 1,
							at: new Date().toISOString(),
							kind: "reply",
							text: "Keep the author index local? <img src=x>",
						},
					]
				: [],
		runs: [],
		diff: state === "review" ? "+export const count = 1" : undefined,
	})),
});

export async function verifyWorkspace(cwd) {
	const require = createRequire(resolve(cwd, "package.json"));
	let provider = "playwright/test";
	try {
		provider = require.resolve("@playwright/test");
	} catch {}
	const { chromium, expect } = require(provider);
	const browser = await chromium.launch({ headless: true });
	try {
		for (const width of [1440, 390]) {
			const state = fixture();
			const requests = [],
				errors = [];
			let offline = false;
			let rejectIntegration = true;
			const http = server(
				{
					snapshot: () => state,
					dispatch(action) {
						requests.push(action);
						if (action.action === "integrate") {
							if (rejectIntegration) return { ok: false, error: "Checkout changed" };
							const task = state.tasks.find((t) => t.id === action.id);
							Object.assign(task, { state: "stopped", checkout: state.project });
							state.revision = "snapshot-2";
						}
						if (action.action === "verify") {
							Object.assign(state.tasks[0], { state: "verifying", reason: "" });
						}
						if (action.action === "accept" && action.id === "save-books") {
							Object.assign(state.tasks[0], { state: "done", section: "Done" });
						}
						if (action.action === "message") {
							const task = state.tasks.find((t) => t.id === action.id);
							task.messages.push({ id: 2, kind: "message", status: "sent", text: action.text });
						}
						if (action.action === "start") {
							state.tasks[0].state = "queued";
							state.tasks[0].eligible = false;
						}
						return { ok: true };
					},
				},
				"test-token",
			).listen(0, "127.0.0.1");
			await once(http, "listening");
			try {
				const context = await browser.newContext({
					viewport: { width, height: 844 },
					reducedMotion: width === 390 ? "reduce" : "no-preference",
				});
				const page = await context.newPage();
				page.on("pageerror", (e) => errors.push(e.message));
				page.setDefaultTimeout(5500);
				await page.route("**/api/state", (route) => (offline ? route.abort() : route.continue()));
				await page.goto("http://127.0.0.1:" + http.address().port + "/#test-token");
				const button = (name) => page.getByRole("button", { name });
				const press = (name) => button(name).first().press("Enter");
				const fits = async () =>
					assert.ok(
						await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
						"overflow at " + width,
					);
				const capture = async (name) => {
					if (process.env.WORKSPACE_SCREENSHOTS)
						await page.screenshot({
							animations: "disabled",
							path: resolve(process.env.WORKSPACE_SCREENSHOTS, name + "-" + width + ".png"),
						});
					await fits();
				};
				const showList = async () => {
					if (width <= 860) {
						await press("Show tasks");
						await expect(page.getByRole("searchbox")).toBeFocused();
					}
				};
				await expect(page.getByRole("searchbox")).toBeVisible();
				assert.equal(new URL(page.url()).hash, "");
				await capture("backlog");
				await page.getByRole("checkbox", { name: "Select save-books" }).press("Space");
				await press(/Preview selected/);
				await expect(page.getByRole("dialog")).toContainText("/tmp/test/reading-list");
				assert.equal(requests.length, 0);
				await capture("preview");
				await page.keyboard.press("Escape");
				await expect(button(/Preview selected/)).toBeFocused();
				await press(/Preview selected/);
				await page.getByRole("checkbox", { name: /Includes web UI/ }).check();
				await press(/Confirm start/);
				await expect.poll(() => requests[0]?.ui).toBe(true);
				await expect.poll(() => requests.length).toBe(1);
				assert.deepEqual(requests[0].ids, ["save-books"]);
				assert.equal(requests[0].revision, "snapshot-1");
				assert.ok(requests[0].requestId);
				await expect(page.getByRole("dialog")).toHaveCount(0);
				await showList();
				await page.getByRole("radio", { name: /All/ }).focus();
				await page.keyboard.press("/");
				await expect(page.getByRole("searchbox")).toBeFocused();
				await press(/Find books by author/);
				await expect(page.getByRole("heading", { name: /Find books by author/ })).toBeVisible();
				await expect(page.locator("img")).toHaveCount(0);
				const input = page.getByRole("textbox", { name: "Message text" });
				await input.fill("Yes, keep it local.");
				await capture("thread");
				offline = true;
				await expect(page.getByText("Disconnected").first()).toBeVisible();
				await expect(input).toHaveValue("Yes, keep it local.");
				await expect(button("Send message")).toBeDisabled();
				offline = false;
				await expect(button("Send message")).toBeEnabled();
				await press("Send message");
				await expect(input).toHaveValue("");
				await expect(page.getByText("Yes, keep it local.")).toBeVisible();
				assert.equal(requests[1].action, "message");
				await page.getByLabel("Message type").selectOption("revise");
				await input.fill("Use an offline index");
				await press("Preview revision");
				await capture("revision");
				await press("Apply revision");
				await expect.poll(() => requests.length).toBe(3);
				assert.equal(requests[2].action, "revise");
				await expect(page.getByRole("dialog")).toHaveCount(0);
				await showList();
				await page.getByRole("radio", { name: /All/ }).focus();
				await page.keyboard.press("ArrowRight");
				await page.keyboard.press("ArrowRight");
				await expect(page.getByRole("radio", { name: /Inbox/ })).toBeChecked();
				await expect(button(/Сохранение книг/)).toHaveCount(0);
				await press(/Export reading history/);
				await expect(page.getByText("+export const count = 1")).toBeHidden();
				await page.getByText("Changes", { exact: true }).press("Enter");
				await expect(page.getByText("+export const count = 1")).toBeVisible();
				await capture("review");
				await press("Accept result");
				assert.equal(requests.length, 3);
				await press("Confirm acceptance");
				await expect.poll(() => requests.length).toBe(4);
				assert.equal(requests[3].action, "accept");
				await expect(page.getByRole("dialog")).toHaveCount(0);
				await press("Switch to dark theme");
				await capture("dark");
				await showList();
				await press(/Restore archived books/);
				await input.fill("Only restore recent books.");
				await press("Send answer");
				await expect.poll(() => requests[4]?.action).toBe("answer");
				await expect(input).toHaveValue("");
				await showList();
				await page.getByRole("radio", { name: /Inbox/ }).focus();
				await page.keyboard.press("ArrowLeft");
				await page.keyboard.press("ArrowLeft");
				await expect(page.getByRole("radio", { name: /All/ })).toBeChecked();
				await press(/AAAA/);
				if (width <= 860) await expect(button("Show tasks")).toBeFocused();
				await fits();
				await press("Runs");
				await expect(page.getByText("No runs recorded.")).toBeVisible();
				state.limit = 2;
				for (const task of state.tasks.slice(0, 2)) {
					Object.assign(task, {
						state: "integrate",
						stage: "verify",
						checkout: "/workers/" + task.id,
						runs: [{ id: task.id + "-run", state: "integrate" }],
						diff: "diff --git a/test b/test\n" + "+new line\n".repeat(200),
					});
				}
				await page.reload();
				await page.getByRole("radio", { name: /Pipeline/ }).click();
				await press(/Сохранение книг/);
				if (width === 1440) await press("Switch to light theme");
				await press(/^Integrate$/);
				await press("Confirm integration");
				await expect(page.getByRole("dialog")).toContainText("Checkout changed");
				const toast = page.getByRole("status").filter({ hasText: "Integrated save-books" });
				await expect(toast).toHaveCount(0);
				rejectIntegration = false;
				await press("Confirm integration");
				await expect(page.getByRole("dialog")).toHaveCount(0);
				await expect(toast).toBeVisible();
				await expect(toast).toContainText("Verify");
				await expect(page.locator("article .status")).toHaveText("Ready to verify");
				await expect(button(/^Verify$/)).toBeEnabled();
				await capture("integrated");
				await showList();
				await press(/Find books by author/);
				await expect(button(/^Integrate$/)).toBeDisabled();
				await expect(button("Open save-books")).toBeVisible();
				await capture("integration-wait");
				await press("Open save-books");
				await expect(page.locator("article .status")).toHaveText("Ready to verify");
				assert.equal(requests.filter((r) => r.action === "integrate").length, 2);
				await expect(toast).toHaveCount(0, { timeout: 8000 });
				await page.reload();
				await expect(button(/Ready to verify.*save-books/)).toBeVisible();
				await expect(toast).toHaveCount(0);
				await page.getByRole("radio", { name: /Pipeline/ }).click();
				Object.assign(state.tasks[0], {
					state: "failed",
					reason:
						"npm warn deprecated\n".repeat(60) +
						"Code style issues found in 7 files. Run Prettier with --write to fix.",
					events: [{ stage: "verify", action: "verify", result: "Check failed" }],
				});
				await expect(button(/Verification failed.*save-books/)).toBeVisible();
				await expect(button(/Waiting to integrate.*search-library/)).toBeVisible();
				await press(/Find books by author/);
				await expect(button(/^Integrate$/)).toBeDisabled();
				await press("Open save-books");
				await expect(page.getByText("Formatting issues in 7 files.")).toBeVisible();
				await expect(page.locator('[aria-current="step"]')).toContainText("Verify");
				await expect(button(/^Retry checks$/)).toBeInViewport();
				await expect(page.getByText(/npm warn deprecated/)).toBeHidden();
				await capture("failed-check");
				await page.getByText("Check output", { exact: true }).press("Enter");
				await expect(page.getByText(/npm warn deprecated/)).toBeVisible();
				await page.getByText("Check output", { exact: true }).press("Enter");
				await press(/^Resume agent$/);
				await expect(page.getByRole("dialog")).toContainText("another agent run");
				await page.keyboard.press("Escape");
				await press(/^Retry checks$/);
				await press("Verify candidate");
				await expect.poll(() => requests.at(-1).action).toBe("verify");
				assert.equal(
					requests.some((r) => r.action === "retry"),
					false,
				);
				await expect(page.locator(".decision-title")).toContainText("Verifying");
				Object.assign(state.tasks[0], { state: "review", stage: "deliver", report: "Checks passed" });
				await press("Accept result");
				await press("Confirm acceptance");
				await expect(page.locator(".decision-title")).toContainText("Done");
				await showList();
				await expect(button(/Done.*save-books/)).toBeVisible();
				await press(/Find books by author/);
				await expect(button(/^Integrate$/)).toBeEnabled();
				await expect(button("Open save-books")).toHaveCount(0);
				await press(/^Integrate$/);
				await expect(button("Confirm integration")).toBeEnabled();
				state.revision = "new-owner";
				Object.assign(state.tasks[0], { state: "verifying", stage: "verify", section: "Now" });
				await expect(page.getByRole("dialog")).toContainText("Finish save-books");
				await expect(button("Confirm integration")).toHaveCount(0);
				await page.getByRole("dialog").getByRole("button", { name: "Open save-books" }).click();
				await expect(page.locator(".decision-title")).toContainText("Verifying");
				assert.equal(requests.filter((r) => r.action === "integrate").length, 2);
				await fits();
				assert.deepEqual(errors, []);
				await context.close();
			} finally {
				http.closeAllConnections();
				http.close();
			}
		}
	} finally {
		await browser.close();
	}
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
	await verifyWorkspace(process.argv[2] || process.cwd());
	console.log(
		"Workspace UI OK · launch, messages, reconnect, revision, integration, review, keyboard and mobile",
	);
}
