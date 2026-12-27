import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// Use the generated project's reporter even in the small CLI fixtures.
export function titleFixture(cwd, body) {
	mkdirSync(join(cwd, "tests"), { recursive: true });
	copyFileSync(new URL("fixtures/title-ci.mjs", import.meta.url), join(cwd, "title-ci.mjs"));
	writeFileSync(join(cwd, "tests/acceptance.test.mjs"),
		'import test from "node:test";\nimport assert from "node:assert/strict";\n' + body);
}
