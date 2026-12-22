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

const gateChecks = { ...checks, schema: true, compatibility: true, permissions: true, retry: true };
export const verificationGate = record => record?.stage === "verify" && ["reviewer", "contract"].includes(record.role);
export const gateFormat = [
	"If blocked, use this first line with no trailing punctuation. Omit the optional index if unavailable.",
	"BLOCKED <check> <cause> [index]",
	"For missing-evidence, append the missing row’s 1-based index from trusted results without brackets.",
	"Check codes: " + Object.keys(gateChecks).join(", "),
	"Cause codes: " + Object.keys(causes).join(", "),
].join("\n");

export function gateDiagnostic(note, count) {
	const match = /^BLOCKED ([a-z-]+) ([a-z-]+)(?: ([1-9][0-9]*))?$/.exec(note.trimStart().split(/\r?\n/, 1)[0]);
	if (!match) return;
	const [, check, cause, index] = match;
	if (!known(gateChecks, check) || !known(causes, cause)) return;
	if (!index) return { check, cause };
	const criterion = Number(index);
	if (Number.isSafeInteger(criterion) && criterion <= count) return { check, cause, criterion };
}

export function missingTarget(data, rows) {
	if (!Array.isArray(rows) || data?.cause !== "missing-evidence" || !known(gateChecks, data.check) ||
		Object.keys(data).some(key => !["check", "cause", "criterion"].includes(key))) return;
	if (Object.hasOwn(data, "criterion")) {
		const index = data.criterion;
		if (Number.isSafeInteger(index) && index > 0 && rows[index - 1]?.observation === null) return rows[index - 1];
		return;
	}
	const gaps = rows.filter(r => r?.observation === null);
	if (gaps.length === 1) return gaps[0];
}

export function resolvedGate({ failed, criterion }, rows) {
	const target = missingTarget(failed.diagnostic, failed.observations);
	if (!target || target.criterion !== criterion || !Array.isArray(rows) ||
		rows.length !== failed.observations.length || !rows.every((r, i) => r?.criterion === failed.observations[i]?.criterion)) return false;
	const updated = rows[failed.observations.indexOf(target)];
	return typeof updated.observation === "string" && !!updated.observation.trim() &&
		updated.source?.startsWith?.("Supplemental probe · ") === true;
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
	"If blocked, use this first line with no trailing punctuation. Use unavailable for unknown fields.",
	"BLOCKED <check> <cause>",
	"If a required observation is missing, use this exact first line",
	"BLOCKED coverage missing-evidence",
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

function validDecline(row, failed) {
	const last = failed.sessions.at(-1);
	if (failed.reason !== "verify-" + last.role + "-declined" || last.ok !== false ||
		!failed.sessions.every(s => s.stage === "verify" && s.work === row.revision && s.assigned === true)) return false;
	if (verificationQA(last)) return ["uncovered", "missing-evidence"].includes(failed.diagnostic?.cause) &&
		!("observations" in failed);
	const jobs = row.required.filter(r => r.stage === "verify");
	return verificationGate(last) && resolvedGate(row.recovery, row.observations) &&
		failed.sessions.every((s, i) => s.role === jobs[i]?.role && s.ok === (s !== last) &&
			!!s.agent && (s.agent === "lead") === (row.mode === "solo" && s.role !== "reviewer") &&
			row.sessions.some(fresh => fresh.stage === "verify" && fresh.role === s.role && fresh.assigned && fresh.ok));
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
	if (!failed.sessions.length || failed.sessions.some(s => !s?.prompt || s.exit !== 0 ||
		!Number.isFinite(s.elapsedMs) || s.elapsedMs < 0 || (s.assigned && s.finish !== revision))) return false;
	if (defect ? revision === row.revision || failed.reason !== "verify-boundary" || !(failed.count > 0) ||
		!failed.sessions.every(s => s.stage === "implement" && s.ok) :
		kind !== "missing" || revision !== row.revision || !validDecline(row, failed)) return false;
	return row.sessions.filter(s => s.stage === "verify").every(s =>
		s.finish === row.revision && !failed.sessions.some(old => old.prompt === s.prompt || (old.agent === s.agent && s.agent !== "lead")));
}
