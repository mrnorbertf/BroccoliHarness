// Playwright driver for the generated project's installed dashboard.
import { once } from "node:events";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { createInterface } from "node:readline";

const root = process.argv[2];
const require = createRequire(join(root, "package.json"));
const { chromium, expect } = require("@playwright/test");
const { dashboard } = await import(pathToFileURL(join(root, ".agents/scripts/dashboard.mjs")));
process.chdir(root);
const server = dashboard().listen(0, "127.0.0.1");
let browser;
try {
	await once(server, "listening");
	browser = await chromium.launch({ headless: true });
	const page = await browser.newPage();
	const errors = [];
	page.on("pageerror", error => errors.push(error.message));
	page.on("console", message => {
		if (message.type() === "error" && !message.text().includes("net::ERR_FAILED"))
			errors.push(message.text());
	});
	const role = (role, name) => page.getByRole(role, { name, exact: true });
	const stages = role("list", "Stages");
	const nav = role("navigation", "Tasks");
	const named = {
		dark: role("button", "Switch to dark theme"),
		light: role("button", "Switch to light theme"),
		current: page.locator('[aria-current="step"]'),
		lastWorker: page.locator('[aria-current="step"] #crew article').last(),
		firstStage: page.locator(".step").first(),
		activity: role("button", "Activity"),
		workflow: role("button", "Workflow"),
		firstEvent: page.locator("#events li").first(),
		first: page.getByRole("link", { name: /First project/ }),
		second: page.getByRole("link", { name: /Second/ }),
		picker: role("button", "Toggle tasks"),
		search: page.getByRole("searchbox"),
		filter: role("button", "Filter tasks"),
		reset: role("button", "Reset filters"),
		stages, timing: stages.getByText("Verification timing", { exact: false }),
		steps: stages.getByRole("list", { name: "Verification steps" }),
		earlier: role("region", "Activity").getByText("Verification timing · 2s", { exact: true }),
		allSteps: role("list", "Verification steps"),
		debtHeading: nav.getByRole("heading", { name: "Acceptance debt" }),
		debt: role("radio", "Acceptance debt"),
		currentProject: nav.getByRole("link", { name: /Current project/ }),
		historical: nav.getByRole("link", { name: /Historical report/ }),
		debtRegion: role("region", "Acceptance debt"),
		currentStage: stages.locator("[aria-current=step]"),
	};
	for (const [group, options] of [["Task status", ["All", "In progress"]], ["Event source", ["Codex", "Workflow"]]])
		for (const name of options) named[name] = role("radiogroup", group).getByRole("radio", { name });
	async function invoke([name, action, value]) {
		const el = named[name] ?? page.locator(name);
		switch (action) {
			case "open":
				await page.emulateMedia({ reducedMotion: "no-preference" });
				await page.addInitScript(() => {
					window.motion = [];
					document.addEventListener("animationstart", event => window.motion.push(event.animationName));
				});
				return page.goto("http://127.0.0.1:" + server.address().port).then(() => null);
			case "reload": return page.reload().then(() => null);
			case "offline": return page.route("**/api/tasks", route => route.abort());
			case "online": return page.unroute("**/api/tasks");
			case "noStorage": return page.addInitScript(() => {
				Object.defineProperty(window, "localStorage", {
					get() { throw new DOMException("Storage unavailable", "SecurityError"); },
				});
			});
			case "reduced":
				await page.emulateMedia({ reducedMotion: "reduce" });
				return page.evaluate(() => { window.motion = []; });
			case "motion": return page.evaluate(() => window.motion);
			case "animations": return expect.poll(() => page.evaluate(() => window.motion)).toEqual(expect.arrayContaining(value));
			case "width": return page.setViewportSize({width: value[0], height: value[1]});
			case "fits": return page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
			case "lines": return el.evaluate((header) => {
				const title = [...header.childNodes].find(node =>
					node.nodeType === Node.TEXT_NODE && node.textContent.trim() === "Tasks");
				if (!title) return 0;
				const range = document.createRange();
				range.selectNodeContents(title);
				return range.getClientRects().length;
			});
			case "background": return el.evaluate(node => getComputedStyle(node).backgroundColor);
			case "key": return page.keyboard.press(value);
			case "title": return expect(page).toHaveTitle(new RegExp(value));
			case "textVisible": return expect(page.getByText(value)).toBeVisible();
			case "textCount": return expect(page.getByText(value[0], { exact: false })).toHaveCount(value[1]);
			case "errors": return errors;
			case "count": return el.count();
			case "focus": return el.focus();
			case "press": return el.press(value);
			case "click": return el.click();
			case "fill": return el.fill(value);
			case "toBeVisible": case "toBeHidden": case "toBeFocused": case "toBeChecked":
			case "toBeInViewport": case "toHaveCount": case "toHaveText": case "toContainText":
				return expect(el)[action](value ?? undefined);
			default: throw Error("Unknown browser operation " + action);
		}
	}
	for await (const line of createInterface({input:process.stdin})) {
		try { console.log(JSON.stringify({result: await invoke(JSON.parse(line)) ?? null})); }
		catch (error) { console.log(JSON.stringify({error: error.message})); break; }
	}
} finally {
	await browser?.close();
	server.close();
}
