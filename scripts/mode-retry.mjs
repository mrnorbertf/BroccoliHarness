import { createHash } from "node:crypto";

const checks = {
	reset: "reset restores the expected initial state",
	transition: "the required state transition updates all relevant values",
	keyboard: "the required action works from the keyboard",
	persistence: "saved state survives reopening",
	design: "the UI meets the supplied design requirements",
	coverage: "the checks exercise the requested behavior",
	acceptance: "the operation meets the stated acceptance criteria",
};
const causes = {
	"stale-state": "previous state remains visible or active",
	"missing-behavior": "required behavior is missing",
	"missing-evidence": "required evidence is absent",
	uncovered: "the behavior has no test coverage",
	uncertain: "acceptance could not be confirmed",
	inaccessible: "the action is inaccessible",
	"lost-data": "expected data was lost",
};
const known = (codes, key) => typeof key === "string" && Object.hasOwn(codes, key);
export const verificationQA = record => record?.role === "qa" && record.stage === "verify";

export function diagnostic(note) {
	const [decision, check, cause, extra] = note.trimStart().split(/\r?\n/, 1)[0].split(/[ \t]+/);
	if (decision.toUpperCase() !== "BLOCKED" || extra) return { check: null, cause: null };
	return { check: known(checks, check) ? check : null, cause: known(causes, cause) ? cause : null };
}

// Fingerprint the complete local attempt, including the bounded diagnostic.
export function failureId({ failureId: _, ...attempt }) {
	return createHash("sha256").update(JSON.stringify(attempt)).digest("hex");
}

export function retryContext(prior, current) {
	const last = prior.sessions?.at(-1);
	const { check, cause } = prior.diagnostic ?? {};
	const controls = ["task", "mode", "input", "prompt", "grader", "model", "effort", "entry"];
	if (prior.status !== "failed" || prior.reason !== "verify-qa-declined" ||
		!verificationQA(last) || last.assigned !== true || last.exit !== 0 || last.ok !== false ||
		prior.criteria !== current.criteria || !controls.every(key => current[key] && current[key] === prior[key]) ||
		!current.required.some(verificationQA) || JSON.stringify(current.required) !== JSON.stringify(prior.required) ||
		!known(checks, check) || !(cause === null || known(causes, cause)) || prior.failureId !== failureId(prior))
		throw Error("Invalid QA retry evidence");
	return { id: prior.failureId, check, cause };
}

export function correction(record, retry) {
	if (!retry) return "";
	const { check, cause } = retry;
	if (record.stage === "implement")
		return "Ensure " + checks[check] + "." + (cause ? " Reported issue: " + causes[cause] + "." : "");
	if (verificationQA(record))
		return "Independently check the current candidate: " + checks[check] +
			". Only if this and every other requirement pass, use the exact first line APPROVED " + check + ".";
	return "";
}

export const qaFormat = [
	"If blocked, use the first line BLOCKED <check> <cause>. Use unavailable for unknown fields.",
	"Check codes: " + Object.keys(checks).join(", "),
	"Cause codes: " + Object.keys(causes).join(", "),
].join("\n");

export function confirmed(row, runs) {
	const prior = runs.find(r => r.failureId === row.retryOf);
	if (!prior || !row.retryOf) return false;
	try {
		const retry = retryContext(prior, row);
		return row.recheck === retry.check && row.sessions.some(s =>
			verificationQA(s) && s.assigned === true && s.rechecked === retry.check);
	} catch {
		return false;
	}
}

export function recoveryIdentity(row, kind) {
	const { task, mode, input, prompt, grader, model, effort, entry, required, criteria } = row;
	const retained = s => ["diagnose", "design"].includes(s.stage) || (kind === "missing" && s.stage === "implement");
	return failureId({ task, mode, input, prompt, grader, model, effort, entry, required, criteria,
		prefix: row.sessions.filter(retained), phases: row.phases.filter(retained) });
}

export function validRecovery(row) {
	const { kind, revision, failed, criterion, identity, fingerprint } = row.recovery ?? {};
	const defect = kind === "defect";
	const reviewer = row.sessions.find(s => s.stage === "verify" && s.role === "reviewer");
	if (!Array.isArray(row.phases) || !row.criteria || !criterion || !revision || identity !== recoveryIdentity(row, kind) ||
		!failed || failed.status !== "failed" || !Array.isArray(failed.sessions) ||
		!reviewer?.assigned || reviewer.agent === "lead" || !Array.isArray(failed.phases) ||
		failed.phases.map(p => p.stage).join() !== (defect ? "implement,verify" : "verify") ||
		failed.phases.at(-1).ok !== false || !failed.phases.every(p => Number.isFinite(p.elapsedMs) && p.elapsedMs >= 0) ||
		fingerprint !== failureId({ kind, revision, failed, criterion, identity })) return false;
	if (!failed.sessions.length || failed.sessions.some(s => !s.prompt || s.exit !== 0 ||
		!Number.isFinite(s.elapsedMs) || s.elapsedMs < 0 || (s.assigned && s.finish !== revision))) return false;
	if (defect ? revision === row.revision || failed.reason !== "verify-boundary" || !(failed.count > 0) ||
		!failed.sessions.every(s => s.stage === "implement" && s.ok) :
		kind !== "missing" || revision !== row.revision || failed.reason !== "verify-qa-declined" ||
		!["uncovered", "missing-evidence"].includes(failed.diagnostic?.cause) ||
		!failed.sessions.every(s => s.stage === "verify" && s.work === revision) ||
		!verificationQA(failed.sessions.at(-1)) ||
		failed.sessions.at(-1).ok !== false) return false;
	return row.sessions.filter(s => s.stage === "verify").every(s =>
		s.finish === row.revision && !failed.sessions.some(old => old.prompt === s.prompt || (old.agent === s.agent && s.agent !== "lead")));
}
