import { createRequire } from "node:module";
import { resolve } from "node:path";

// Transport for the Rust-owned journey. It forwards API traffic to the
// fixture and keeps Playwright handles in the process that created them.
async function transport(cwd) {
	const { createInterface } = await import("node:readline");
	const require = createRequire(resolve(cwd, "package.json"));
	let provider = "playwright/test";
	try {
		provider = require.resolve("@playwright/test");
	} catch {}
	const { chromium, expect } = require(provider);
	const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
	const pending = new Map();
	let browser, context, page, id = 0;
	const send = (value) => process.stdout.write(JSON.stringify(value) + "\n");

	function locate(spec) {
		const scope = spec.inside ? locate(spec.inside) : page;
		let locator;
		if (spec.role)
			locator = scope.getByRole(spec.role, { name: spec.pattern ? new RegExp(spec.pattern) : spec.name ?? undefined });
		else if (spec.css) locator = scope.locator(spec.css);
		else if (spec.label) locator = scope.getByLabel(spec.label);
		else locator = scope.getByText(spec.textPattern ? new RegExp(spec.textPattern) : spec.text, { exact: spec.exact });
		if (spec.hasText) locator = locator.filter({ hasText: spec.hasText });
		return spec.first ? locator.first() : locator;
	}

	async function routeRequest(route, name) {
		const idForRequest = ++id;
		const reply = new Promise((resolve) => pending.set(idForRequest, resolve));
		send({
			kind: "route", id: idForRequest, route: name,
			...(name === "action" ? { body: route.request().postDataJSON() } : {}),
		});
		const response = await reply;
		return response.abort ? route.abort() : route.fulfill(response);
	}

	async function command(msg) {
		switch (msg.op) {
			case "launch":
				browser = await chromium.launch({ headless: true });
				break;
			case "context":
				context = await browser.newContext({
					viewport: { width: msg.width, height: 844 },
					reducedMotion: msg.width === 390 ? "reduce" : "no-preference",
				});
				page = await context.newPage();
				page.on("pageerror", (error) => send({ kind: "pageerror", error: error.message }));
				page.setDefaultTimeout(5500);
				await page.route("**/api/state", (route) => routeRequest(route, "state"));
				await page.route("**/api/action", (route) => routeRequest(route, "action"));
				await page.goto(msg.address);
				break;
			case "closeContext":
				await context.close();
				break;
			case "action":
				if (!["press", "focus", "check", "fill", "click", "selectOption"].includes(msg.method))
					throw new Error("Unsupported Playwright action");
				await locate(msg.target)[msg.method](...msg.args);
				break;
			case "expect":
				if (!["toBeVisible", "toBeHidden", "toHaveCount", "toBeFocused", "toBeEnabled", "toBeDisabled",
					"toHaveValue", "toContainText", "toHaveText", "toBeChecked", "toBeInViewport"].includes(msg.matcher))
					throw new Error("Unsupported Playwright matcher");
				await expect(locate(msg.target))[msg.matcher](...msg.args);
				break;
			case "hash":
				return new URL(page.url()).hash;
			case "fits":
				return page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
			case "keyboard":
				await page.keyboard.press(msg.key);
				break;
			case "reload":
				await page.reload();
				break;
			case "screenshot":
				await page.screenshot({ animations: "disabled", path: msg.path });
				break;
			case "idle":
				await new Promise((resolve) => setTimeout(resolve, 30));
				break;
			default:
				throw new Error("Unsupported browser command");
		}
	}
	input.on("line", async (line) => {
		try {
			const message = JSON.parse(line);
			if ("routeReply" in message) {
				const resolve = pending.get(message.routeReply);
				pending.delete(message.routeReply);
				resolve(message.response);
				return;
			}
			if (message.op === "quit") {
				input.close();
				process.stdin.destroy();
				return;
			}
			send({ kind: "reply", value: await command(message) });
		} catch (error) {
			send({ kind: "reply", error: error.message });
		}
	});
	input.once("close", async () => {
		for (const resolve of pending.values()) resolve({ abort: true });
		pending.clear();
		await browser?.close();
	});
}
if (import.meta.main) await transport(process.argv[2]);
