import { expect, test } from "vitest";
import { product } from "../../../package.json";
import { isReady } from "./health";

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
