
		import { test } from "node:test";
		import { strictEqual } from "node:assert";
		test("[sample] Actual pass", () => strictEqual(process.env.BROCCOLI_SCENARIO_ID, undefined));
		test.skip("[sample] Skipped", () => {});
		test.todo("[sample] Todo");
		test("[other] Unrelated", () => console.log("✔ [sample] Lookalike"));
	