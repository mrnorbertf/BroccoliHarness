import { createHash } from "node:crypto";
import { readFileSync, lstatSync, readlinkSync } from "node:fs";
import { ensure, currentCrew } from "./tasks.mjs";
import { checkAssignments } from "./role-plan.mjs";

// Treat any edit to a test, snapshot or inline Rust test as potentially
// changing the expected outcome. No attempt to infer intent from a diff.
export function expectationDigest(files) {
	const hash = createHash("sha256");
	for (const file of files.sort()) {
		const test = /(^|\/)(__tests__|tests?|specs?|e2e|__snapshots__)\/|[.](test|spec|snap)([.]|$)|(^|\/)(playwright|vitest|jest)[.]config[.]/.test(file);
		if (!test && !file.endsWith(".rs")) continue;
		const body = lstatSync(file).isSymbolicLink() ? readlinkSync(file) : readFileSync(file);
		if (test || body.includes("#[test]") || body.includes("#[cfg(test)]") || body.includes("::test]"))
			hash.update(JSON.stringify(file)).update(body);
	}
	return hash.digest("hex");
}

export function recordFailure(state, actor, sha, digest, detail) {
	const failures = actor.verification?.steps.filter(step => step.status === "failed" && !["Scope check", "Preflight", "Frozen install"].includes(step.name)).map(step => step.name);
	if (!failures?.length) return;
	const diagnostics = actor.verification.steps.filter(step => step.status === "failed" && step.diagnostic)
		.map(step => step.diagnostic);
	const failure = { revision: sha, digest, failures, detail: [detail, ...diagnostics].filter(Boolean).join(" · ") ||
		"Failed check did not provide an assertion message", evidence: actor.evidence };
	state.failedExpectations ??= failure;
	actor.failedExpectations = failure;
}

export function reviewExpectations(state, sha, digest, reason) {
	const original = state.failedExpectations;
	if (!original || original.digest === digest) return;
	ensure(reason?.trim().length >= 12, "Tests changed after failure. Explain why with --expectation-change before --manual or --full");
	const roles = [...new Set([...(state.roles ?? []), "reviewer"])];
	checkAssignments({ ...state, roles, recovery: state.recovery ?? { kind: "expectations" } }, sha);
	const reviewer = [...currentCrew(state).values()].find(e => e.role === "reviewer" && e.action === "finish" &&
		e.revision === sha && e.agent !== "lead" && !state.history.some(job => job.agent === e.agent && job.role === "implementer") &&
		/^requirements-preserved\s+.{12,}/i.test(e.result));
	ensure(reviewer, "Independent reviewer must finish with requirements-preserved and explain the original requirement");
	return { original, digest, reason, reviewer: reviewer.agent, review: reviewer.result };
}
