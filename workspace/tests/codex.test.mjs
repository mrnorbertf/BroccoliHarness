import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { launch } from "../codex.mjs";

// A private PATH prevents the suite from contacting a configured provider.
function fixture(t) {
	const cwd = mkdtempSync(join(tmpdir(), "broccoli-codex-"));
	const path = process.env.PATH;
	const runtime = process.env.CODEX_APP_RUNTIME_CLI_PATH;
	delete process.env.CODEX_APP_RUNTIME_CLI_PATH;
	process.env.PATH = cwd;
	t.after(() => {
		process.env.PATH = path;
		if (runtime !== undefined) process.env.CODEX_APP_RUNTIME_CLI_PATH = runtime;
		rmSync(cwd, { recursive: true, force: true });
	});
	writeFileSync(join(cwd, "codex"), `#!${process.execPath}
const assert = require("node:assert/strict");
const emit = message => console.log(JSON.stringify(message));
const threadId = "thread", turnId = "turn";
const notify = (method, params) => emit({method,params:{threadId,turnId,...params}});
const finish = (status, durationMs) => notify("turn/completed",{turn:{id:turnId,status,durationMs}});
const usage = (inputTokens, cachedInputTokens, outputTokens, overrides) =>
	notify("thread/tokenUsage/updated", {
		tokenUsage:{total:{inputTokens,cachedInputTokens,outputTokens,private:"transcript"},last:{inputTokens:1}},
		...overrides
	});
let prompt;
require("node:readline").createInterface({input:process.stdin}).on("line", line => {
	const {method,params,id,error} = JSON.parse(line);
	const respond = result => emit({id,result});
	switch (method) {
		case "initialize": respond({}); break;
		case "initialized": break;
		case "config/read": respond({config:{mcp_servers:{outside:{}}}}); break;
		case "thread/start":
		case "thread/resume": {
			assert.equal(params.approvalPolicy,"never");
			assert.equal(params.config.mcp_servers.outside.enabled, false);
			const sandbox = {type:"workspaceWrite",networkAccess:false,writableRoots:[],excludeTmpdirEnvVar:true,excludeSlashTmp:true};
			if(params.sandbox==="read-only")sandbox.type="readOnly";
			if(params.threadId==="unsafe")sandbox.networkAccess=true;
			respond({cwd:process.cwd(),approvalPolicy:"never",thread:{id:params.threadId || threadId},model:"test-model",sandbox});
			break;
		}
		case "turn/start":
			prompt=params.input[0].text;
			assert.equal(params.sandboxPolicy.networkAccess,false);
			if(prompt==="usage") usage(2, 0, 0, {});
			respond({turn:{id:turnId,status:"inProgress"}});
			if(prompt==="usage") {
				usage(6, 3, 1, {});
				usage(6, 3, 1, {});
				usage(99, 0, 99, {turnId:"previous-turn"});
				usage(99, 0, 99, {threadId:"another"});
				finish("completed", 0);
				break;
			}
			if(prompt==="partial") {
				usage(undefined, 0, -1, {});
				finish("completed");
				break;
			}
			notify("item/completed",{threadId:"another",item:{type:"agentMessage",text:"private"}});
			notify("item/completed",{item:{type:"agentMessage",phase:"commentary",text:"Starting"}});
			if(prompt==="stop") break;
			if(prompt==="ask") {
				notify("item/completed",{item:{type:"agentMessage",questions:[{title:"Which records?"}]}});
				finish("completed");
				break;
			}
			if(prompt==="crash") process.exit(1);
			if(prompt==="approval") emit({method:"item/permissions/requestApproval",id:23,params:{threadId,turnId}});
			break;
		case "turn/steer":
			assert.equal(params.expectedTurnId,turnId);
			if(prompt==="unsupported"){ emit({id,error:{code:-32601,message:"secret"}}); break; }
			respond({turnId});
			notify("item/completed",{item:{type:"agentMessage",phase:"final_answer",text:params.input[0].text}});
			finish("completed");break;
		case "turn/interrupt": respond({});finish("interrupted");break;
		default:
			assert.equal(id,23);assert.ok(error);finish("failed");
	}
});
`, { mode: 0o700 });
	const events = [];
	return { cwd, events, onEvent: event => events.push(event) };
}

test("steer the active turn, filter unrelated messages and preserve the reply", async t => {
	const config = fixture(t);
	const run = await launch({ ...config, prompt: "start" });
	assert.equal(run.threadId, "thread");
	assert.ok(run.pid > 0);
	await run.send("selected only");
	assert.equal((await run.done).ok, true);
	assert.deepEqual(config.events, [
		{ type: "progress", text: "Starting" },
		{ type: "reply", text: "selected only" },
	]);
	await assert.rejects(run.send("too late"));
});

test("resume with read-only access and interrupt without claiming success", async t => {
	const run = await launch({ ...fixture(t), prompt: "stop", readOnly: true, threadId: "thread" });
	await run.stop();
	assert.equal((await run.done).ok, false);
	await run.stop();
});

test("no turn starts if the client returns a broader sandbox", async t => {
	await assert.rejects(launch({ ...fixture(t), prompt: "start", threadId: "unsafe" }), /sandbox/i);
});

test("decline new permissions and fail closed on process loss", async t => {
	const config = fixture(t);
	for (const prompt of ["approval", "crash"]) {
		const run = await launch({ ...config, prompt });
		assert.equal((await run.done).ok, false);
	}
});

test("unsupported steering is never acknowledged or retried automatically", async t => {
	const run = await launch({ ...fixture(t), prompt: "unsupported" });
	await assert.rejects(run.send("question"), error => !error.message.includes("secret"));
	await run.stop();
	assert.equal((await run.done).ok, false);
});

test("forward a question once when events race the turn/start reply", async t => {
	const config = fixture(t);
	const run = await launch({ ...config, prompt: "ask" });
	assert.ok((await run.done).ok);
	assert.deepEqual(config.events.filter(event => event.type === "question"), [
		{ type: "question", text: "Which records?" },
	]);
});

test("startup cancellation and missing clients do not leak pending calls", async t => {
	const config = fixture(t);
	const controller = new AbortController();
	const starting = launch({ ...config, prompt: "start", signal: controller.signal });
	controller.abort();
	await assert.rejects(starting, /cancelled/);
	rmSync(join(config.cwd, "codex"));
	await assert.rejects(launch({ ...config, prompt: "start" }), /Codex/);
});

test("Execution records observed usage and timing", async t => {
	const run = await launch({ ...fixture(t), prompt: "usage" });
	assert.deepEqual(await run.done, {
		ok: true,
		usage: { model: "test-model", inputTokens: 6, cachedInputTokens: 3, outputTokens: 1, elapsedMs: 0 },
	});
});

test("Unavailable usage and timing remain explicit without retaining transcripts", async t => {
	const config = fixture(t);
	const partial = await launch({ ...config, prompt: "partial" });
	assert.deepEqual((await partial.done).usage, {
		model: "test-model", inputTokens: null, cachedInputTokens: 0, outputTokens: null, elapsedMs: null,
	});
	const resumed = await launch({ ...config, prompt: "usage", threadId: "thread" });
	assert.deepEqual((await resumed.done).usage, {
		model: "test-model", inputTokens: null, cachedInputTokens: null, outputTokens: null, elapsedMs: 0,
	});
});
