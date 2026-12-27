import { spawn } from "node:child_process";
import { lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { validateUsage } from "./usage.mjs";

const strings = { type: "array", items: { type: "string" } };
const properties = {
	status: { type: "string", enum: ["ready", "blocked", "demo"] },
	summary: { type: "string" },
	evidence: strings,
	artifacts: strings,
};
const schema = { type: "object", properties, additionalProperties: false, required: Object.keys(properties) };

function result(path) {
	try {
		const stat = lstatSync(path);
		if (!stat.isFile() || stat.nlink !== 1 || stat.size > 256 * 1024) throw new Error();
		const data = JSON.parse(readFileSync(path, "utf8"));
		const text = value => typeof value === "string" && value.trim() && !value.includes("\0");
		if (!properties.status.enum.includes(data.status) || !text(data.summary) ||
			Object.keys(data).length !== schema.required.length ||
			![data.evidence, data.artifacts].every(items => Array.isArray(items) && items.every(text)) ||
			data.artifacts.some(file => /[\\:\x00-\x1f]/.test(file) ||
				file.split("/").some(part => !part || part === "." || part === ".."))) throw new Error();
		return data;
	} catch {
		throw new Error("Missing or invalid Codex stage result");
	}
}

// Pass local sign-in and tool paths, never the parent's thread ID or application secrets.
function environment() {
	const env = { BROCCOLI_STAGE_WORKER: "1" };
	for (const name of ["HOME", "USER", "PATH", "SHELL", "CODEX_HOME", "TMPDIR", "LANG", "SystemRoot", "USERPROFILE", "TEMP", "TMP"]) {
		if (process.env[name]) env[name] = process.env[name];
	}
	return env;
}

function run(args, cwd, input, timeoutMs) {
	return new Promise((resolve, reject) => {
		const group = process.platform !== "win32";
		const child = spawn("codex", args, { cwd, env: environment(), detached: group, stdio: ["pipe", "pipe", "ignore"] });
		let failure, counts;
		let pending = "";
		function stop(reason) {
			if (failure) return;
			failure = reason;
			if (child.pid) {
				try {
					if (group) process.kill(-child.pid, "SIGKILL");
					else child.kill("SIGKILL");
				} catch { /* Already exited. */ }
			}
			child.stdin.destroy();
			child.stdout.destroy();
		}
		function interrupt() { stop("Codex stage interrupted"); }
		const timer = setTimeout(() => stop("Codex stage timed out"), timeoutMs);
		process.once("SIGINT", interrupt);
		process.once("SIGTERM", interrupt);

		// Event bodies can contain code, command output and credentials. Retain only usage.
		function consume(line) {
			if (!line.trim() || failure) return;
			try {
				const event = JSON.parse(line);
				if (counts || typeof event.type !== "string" || event.type === "turn.failed") throw new Error();
				if (event.type !== "turn.completed") return;
				counts = {};
				for (const [source, dest] of Object.entries({
					input_tokens: "inputTokens", cached_input_tokens: "cachedInputTokens", output_tokens: "outputTokens",
				})) {
					if (event.usage?.[source] !== undefined) counts[dest] = event.usage[source];
				}
				validateUsage(counts);
			} catch {
				stop("Invalid or failed Codex event stream");
			}
		}
		child.stdout.setEncoding("utf8").on("data", chunk => {
			const lines = (pending + chunk).split("\n");
			pending = lines.pop();
			if (pending.length > 8 * 1024 * 1024) stop("Codex event too large");
			for (const line of lines) consume(line);
		});
		child.stdout.on("error", () => stop("Cannot read Codex events"));
		child.stdin.on("error", () => stop("Cannot send Codex stage packet"));
		child.on("error", () => stop("Cannot start Codex CLI"));
		child.once("close", code => {
			clearTimeout(timer);
			process.off("SIGINT", interrupt);
			process.off("SIGTERM", interrupt);
			consume(pending);
			if (failure || code !== 0 || !counts) reject(new Error(failure ?? "Codex stage did not complete"));
			else resolve(counts);
		});
		child.stdin.end(input);
	});
}

export async function execute({ cwd, packet, write = false, timeoutMs = 900000, model, effort }) {
	if (!cwd || !packet || typeof packet !== "object" || Array.isArray(packet) || typeof write !== "boolean" ||
		!Number.isSafeInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 2147483647 ||
		(effort !== undefined && !["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"].includes(effort)))
		throw new Error("Invalid Codex stage options");
	if (model !== undefined) validateUsage({ model });
	const dir = mkdtempSync(join(tmpdir(), "broccoli-codex-"));
	try {
		const contract = join(dir, "schema.json");
		const output = join(dir, "result.json");
		writeFileSync(contract, JSON.stringify(schema), { mode: 0o600 });
		const args = ["exec", "--ephemeral", "--json", "--sandbox", write ? "workspace-write" : "read-only",
			"--output-schema", contract, "-o", output];
		if (model) args.push("--model", model);
		if (effort) args.push("-c", "model_reasoning_effort=" + JSON.stringify(effort));
		const start = Date.now();
		const usage = await run([...args, "-"], cwd, JSON.stringify(packet), timeoutMs);
		usage.elapsedMs = Math.max(0, Date.now() - start);
		if (model) usage.model = model;
		return { ...result(output), usage };
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
}
