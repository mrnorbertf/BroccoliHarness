import { createInterface } from "node:readline";

const fields = ["model", "inputTokens", "cachedInputTokens", "outputTokens", "waitMs", "elapsedMs", "costUsd"];

export function validateUsage(usage) {
	if (!usage || typeof usage !== "object" || Array.isArray(usage) ||
		!Object.keys(usage).every(key => fields.includes(key))) throw new Error("Invalid usage fields");
	for (const [key, value] of Object.entries(usage)) {
		const valid = key === "model" ?
			typeof value === "string" && /^(?!sk-)[a-z0-9][a-z0-9._:-]{0,95}$/i.test(value) :
			Number.isFinite(value) && value >= 0 && (!key.endsWith("Tokens") || Number.isSafeInteger(value));
		if (!valid) throw new Error("Invalid usage value");
	}
	if (usage.cachedInputTokens > usage.inputTokens) throw new Error("Invalid cached usage");
	return usage;
}

export function usageReport(history, plain) {
	const observations = history.filter(event => event.usage || (event.eventId && event.action !== "work"));
	const rows = observations.map(event => validateUsage(event.usage ?? {}));
	const lines = ["## Observed client usage", ""];
	if (!rows.length) return [...lines, "Model, tokens, wait, execution time and cost unavailable.", ""];
	lines.push("| Event | Model | Input | Cached input | Output | Wait (ms) | Execution (ms) | Cost (USD) |",
		"| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |");
	const render = (label, values) => lines.push("| " + [label, ...values].map(v => plain(v ?? "unavailable")).join(" | ") + " |");
	rows.forEach((row, index) => render(observations[index].eventId, fields.map(key => row[key])));
	render("Observed total", fields.map(key => {
		const values = rows.map(row => row[key]).filter(value => value !== undefined);
		if (!values.length) return;
		const total = key === "model" ? [...new Set(values)].join(", ") : values.reduce((a, b) => a + b);
		return values.length === rows.length ? total : total + " (partial)";
	}));
	return [...lines, "", "Input includes cached input. Totals cover reported client events only.", ""];
}

// Reduce one exec run in memory. Never echo untrusted JSON, even in parser diagnostics.
if (import.meta.main) {
	try {
		if (process.argv.length > 3) throw new Error();
		const usage = validateUsage(JSON.parse(process.argv[2] ?? "{}"));
		if (Object.keys(usage).some(key => key.endsWith("Tokens"))) throw new Error();
		let completed = false;
		for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
			if (!line.trim()) continue;
			const row = JSON.parse(line);
			if (row.type === "turn.failed" || typeof row.type !== "string" || completed) throw new Error();
			if (row.type !== "turn.completed") continue;
			completed = true;
			for (const [source, key] of Object.entries({
				input_tokens: "inputTokens", cached_input_tokens: "cachedInputTokens", output_tokens: "outputTokens",
			})) {
				if (row.usage?.[source] !== undefined) usage[key] = row.usage[source];
			}
		}
		if (!completed) throw new Error();
		console.log(JSON.stringify(validateUsage(usage)));
	} catch {
		console.error("Expected valid usage metadata and one completed Codex exec JSONL run");
		process.exitCode = 1;
	}
}
