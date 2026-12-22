import { attempt, ensure } from "./tasks.mjs";

function publicText(value) {
	return typeof value === "string" && value.trim() && value.length <= 300 &&
		!/[\x00-\x1f]|\.work[\\/]|(?:^|\s)(?:~|[A-Za-z]:)?[\\/]|\b(?:APPROVED|BLOCKED|REJECTED|Bearer|password|secret|api[_-]?key|token)\b/i.test(value);
}

function snapshot(state, revision) {
	const index = attempt(state);
	const qa = state.qa;
	if (qa?.change === state.change && qa.revision === revision && qa.attempt === index) return qa;
	return { change: state.change, revision, attempt: index, matches: [], lead: [] };
}

export function observe(state, revision, args) {
	const [criterion, observation] = args;
	ensure(state.stage === "verify" && state.status === "active" && args.length === 2 &&
		state.scenarios?.includes(criterion) && publicText(observation),
		"Use workflow observe ID 'Scenario' 'Public observation' during verification");
	const qa = snapshot(state, revision);
	qa.lead = qa.lead.filter(row => row.criterion !== criterion);
	qa.lead.push({ criterion, observation });
	state.qa = qa;
}

export function preview(state, revision, scenarios) {
	const qa = snapshot(state, revision);
	qa.matches = (scenarios ?? []).filter(row => row.test && ["passed", "reused"].includes(row.status)).map(({ name, suite, test }) =>
		({ criterion: name, check: suite + " · " + test }));
	state.qa = qa;
}

export function qaHandoff(state, revision) {
	const { change, attempt, matches, lead } = snapshot(state, revision);
	const names = state.scenarios ?? [];
	const rows = [];
	for (const criterion of names) {
		if (rows.length === 32) break;
		if (!publicText(criterion)) continue;
		const match = matches.find(row => row.criterion === criterion);
		const manual = lead.find(row => row.criterion === criterion);
		if (publicText(match?.check))
			rows.push({ criterion, check: match.check, observation: "passed", source: "focused" });
		else if (publicText(manual?.observation))
			rows.push({ criterion, check: "manual", observation: manual.observation, source: "lead" });
		else rows.push({ criterion, check: null, observation: null, source: "gap" });
	}
	return { change, attempt, revision, rows, omitted: names.length - rows.length };
}

export function recover(state, revision, target, args) {
	const [flag, criterion] = args.splice(1);
	ensure(["verify", "deliver"].includes(state.stage) && state.status !== "done" &&
		((flag === "--missing" && target === "verify") || (flag === "--defect" && target === "implement")) &&
		publicText(criterion) && (!state.scenarios?.length || state.scenarios.includes(criterion)),
		"Use back ID verify Reason --missing Scenario or back ID implement Reason --defect Scenario");
	state.roles = [...new Set([...(state.roles ?? []), "reviewer"])];
	if (state.adaptive && !state.adaptive.gates.includes("reviewer")) state.adaptive.gates.push("reviewer");
	state.recovery = { kind: flag.slice(2), criterion, revision };
	return state.recovery;
}
