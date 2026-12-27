import { screenshots, uiInstructions, validateRecord } from "./ui-review.mjs";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { ensure } from "./tasks.mjs";

// The baseline belongs to this task. It also works before the first Git commit.
const skip = new Set([
	"node_modules",
	".git",
	"dist",
	"target",
	".work",
	".next",
	"coverage",
	"playwright-report",
	"test-results",
	"vendor",
]);
export function uiRevision() {
	const hash = createHash("sha256");
	function visit(dir) {
		for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
			a.name.localeCompare(b.name),
		)) {
			const path = join(dir, entry.name);
			if (entry.isDirectory() && !skip.has(entry.name)) visit(path);
			if (!entry.isFile() || /\.(spec|test)\.[jt]sx?$/.test(path)) continue;
			if (
				/\.(jsx|tsx|css|scss|less|html|vue|svelte|astro)$/.test(path) ||
				/^(templates\/product\/)?(apps\/web\/src|\.agents\/dashboard\/src)\/.*\.js$/.test(
					path,
				)
			) {
				hash.update(JSON.stringify(path));
				hash.update(readFileSync(path));
			}
		}
	}
	visit(".");
	return hash.digest("hex");
}

export function checkDesign(state, args, actor, revision) {
	const { stage, change } = state;
	const decision = ["design", "verify", "findings"].includes(stage);
	const supplied = decision && args[1] === "--ds";
	const changed =
		state.uiBaseline &&
		!state.scope?.includes("ui") &&
		uiRevision() !== state.uiBaseline;
	if (supplied || changed)
		state.scope = [...new Set([...(state.scope ?? []), "ui"])];
	if (!state.scope?.includes("ui")) return;
	if (["implement", "verify"].includes(stage)) {
		const design = state.history.findLast(
			(event) => event.action === "pass" && event.stage === "design",
		);
		ensure(
			design?.ds,
			`UI changed. Revisit design using pnpm workflow back ${change} design "review interface" and run pass with --ds`,
		);
		try { validateRecord("design", design.ds, state.scope); }
		catch { throw Error("Revisit design with workflow back " + change + " design. " + uiInstructions("design")); }
	}
	if (decision) {
		ensure(supplied && args.length === 3, uiInstructions(stage));
		const text = args.splice(1)[1].trim();
		validateRecord(stage, text, state.scope);
		if (stage === "verify") {
			ensure(state.revision === revision, "Candidate changed. Return to implement, then capture fresh UI evidence");
			actor.screenshots = screenshots(state, text);
		}
		return text;
	}
	if (stage === "deliver") {
		const verified = state.history.findLast(e => e.action === "verify");
		ensure(verified?.screenshots && JSON.stringify(verified.screenshots) === JSON.stringify(screenshots(state, verified.ds)),
			"UI review missing or changed. Return to verify using back");
	}
}
