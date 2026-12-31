import { describe, expect, test } from "vitest";
import { sceneTitle } from "./scene";

describe("Catalog scene titles", () => {
	test("rejects blank input and trims the corrected title", () => {
		expect(sceneTitle("  ")).toBeNull();
		expect(sceneTitle(" Rooftop at dusk ")).toBe("Rooftop at dusk");
	});

	test("rejects titles longer than the input limit", () => {
		expect(sceneTitle("a".repeat(81))).toBeNull();
	});
});
