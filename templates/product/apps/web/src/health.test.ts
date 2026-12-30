import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { product } from "../../../package.json";
import { isReady } from "./health";
import { App } from "./main";

test("only accepts the expected product and a positive health response", () => {
	expect(isReady({ ok: true, product })).toBe(true);
	for (const value of [
		null,
		{},
		{ ok: true, product: "another_product" },
		{ ok: false, product },
	]) {
		expect(isReady(value)).toBe(false);
	}
});

test("renders the initial health check without a browser", () => {
	const html = renderToStaticMarkup(createElement(App));
	expect(html).toContain(`>${renderToStaticMarkup(product)}</h1>`);
	expect(html).toMatch(/<button\b[^>]*>Check API<\/button>/);
	expect(html).toContain('role="status">Ready to check</');
});
