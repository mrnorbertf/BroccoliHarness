import { verificationTiming } from "../.agents/scripts/report.mjs";

const checks = new Map(Object.entries({
	product: "Reproduce the broken behavior and assert the corrected outcome.",
	test: "Run the assertion against a known defect and a passing control.",
	environment: "Remove the prerequisite, check the diagnostic, restore it and rerun.",
	timing: "Control completion order and verify both interleavings.",
	evidence: "Omit the required evidence, then supply it and verify acceptance.",
	planning: "Compare planned and actual checks before and after a plan correction.",
	scope: "Change an unmapped file and confirm selection expands to cover it.",
}));

function classify(event, labels) {
	if (labels.size) return labels.size === 1 ? [...labels][0] : "unknown";
	const signals = new Set();
	for (const step of verificationTiming(event)?.steps ?? []) {
		if (step.status !== "failed") continue;
		if (step.name === "Scope check") signals.add("scope");
		else if (["Frozen install", "Preflight"].includes(step.name)) signals.add("environment");
		else signals.add("unknown");
	}
	if (!signals.size && Array.isArray(event.scenarios) && event.scenarios.some(s => s?.status === "missing"))
		return "evidence";
	return signals.size === 1 ? [...signals][0] : "unknown";
}

function union(intervals) {
	let total = 0, end = -Infinity;
	for (const [a, b] of intervals.sort((x, y) => x[0] - y[0])) {
		total += Math.max(0, b - Math.max(a, end));
		end = Math.max(end, b);
	}
	return total;
}

// Native workflows stamp the start, JS workflows stamp the end.
function retryInterval(times, i, timing) {
	if (!times || !timing) return;
	const at = times[i], duration = timing.durationMs;
	const start = at + duration <= times[i + 1];
	const end = at - duration >= times[i - 1];
	if (duration && start === end) return;
	return start ? [at, at + duration] : [at - duration, at];
}

function lane(event) {
	if (event.action !== "series") return event.action;
	const ids = event.series?.ids;
	return Array.isArray(ids) && ids.length && ids.every(id => typeof id === "string" && id)
		? JSON.stringify([...ids].sort()) : Symbol();
}

export function verificationFeedback(tasks) {
	const failures = [], elapsed = [], runtime = [], episodes = new Map();
	let attempts = 0, retries = 0, accepted = 0, missingElapsed = 0, missingRetries = 0;
	for (const { history, times } of tasks) {
		const delivery = history.findLastIndex(e => e.action === "pass" && e.status === "done");
		if (delivery >= 0) {
			accepted++;
			if (times) elapsed.push([times[0], times[delivery]]);
			else missingElapsed++;
		}
		const pending = new Map();
		let last;
		for (const [i, event] of history.entries()) {
			const { action, status } = event;
			if (last && ["resume", "back"].includes(action) && typeof event.result === "string") {
				const tag = /^\[cause:([^\]]+)\]/.exec(event.result)?.[1];
				if (tag) last.labels.add(checks.has(tag) ? tag : "unknown");
			}
			if (!["verify", "integration", "series"].includes(action) || !["active", "blocked"].includes(status)) continue;
			last = undefined;
			const attempt = ++attempts;
			const key = lane(event);
			const episode = pending.get(key) ?? [];
			if (episode.length) {
				retries++;
				if (i <= delivery) {
					const interval = retryInterval(times, i, verificationTiming(event));
					if (interval) runtime.push(interval);
					else missingRetries++;
				}
			}
			if (status === "active") {
				for (const failure of episode) failure.recovery = attempt;
				pending.delete(key);
			} else {
				last = { attempt, recovery: null, kind: action, event, labels: new Set(),
					episode: episode[0]?.episode ?? (action === "series" && typeof event.series?.key === "string"
						? event.series.key : attempt) };
				episode.push(last);
				pending.set(key, episode);
				failures.push(last);
			}
		}
	}
	const links = failures.map(({ attempt, recovery, kind, event, labels, episode }) => {
		const cause = classify(event, labels);
		if (checks.has(cause)) {
			if (!episodes.has(cause)) episodes.set(cause, new Map());
			episodes.get(cause).set(episode, attempt);
		}
		return { attempt, recovery, kind, cause, basis: labels.size ? "label" : cause === "unknown" ? "unknown" : "signal" };
	});
	const cases = [];
	for (const [cause, examples] of episodes) {
		if (examples.size >= 2) cases.push({ cause, attempts: [...examples.values()], check: checks.get(cause) });
	}
	const measuredRetryMs = union(runtime);
	return { measuredRetryMs, measuredRetries: runtime.length, attempts, retries, failures: links, cases, accepted, missingElapsed, missingRetries,
		elapsedMsPerAccepted: accepted && !missingElapsed ? union(elapsed) / accepted : null,
		retryMsPerAccepted: accepted && !missingRetries ? measuredRetryMs / accepted : null };
}
