
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
export function prepare(task, source) {
	writeFileSync(join(source, "item"), "broken");
	return { files: ["item"], brief: "Fix item", goal: "Repair", scope: "web", check(root) {
		if (root === source) throw Error();
		const value = readFileSync(join(root, "item"), "utf8");
		const ok = value === "fixed" || process.env.KIND === "green";
		return { ok, passed: +ok, failed: value === "invalid" ? 2 : +!ok, status: +!ok, summary: "private" };
	} };
}
