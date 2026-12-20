import assert from "node:assert/strict";
import test from "node:test";
import { downloadDesign } from "../scripts/download-design.mjs";

const site = { id: "linear", domain: "linear.app" };
const guide = `---
website: https://linear.app
colors:
  primary: "#5E6AD2"
  canvas: "#010102"
  ink: "#f7f8f8"
---
# Sample
`;
const reply = (text, type = "text/markdown; charset=utf-8") =>
	new Response(text, { headers: { "Content-Type": type } });

test("only the selected guide is requested, original UTF-8 stays intact", async () => {
	const calls = [];
	const result = await downloadDesign(site, async (url, options) => {
		calls.push({ url, options });
		return reply(guide);
	});
	assert.equal(calls.length, 1);
	const [{ url, options }] = calls;
	assert.equal(url, "https://www.shadcn.io/design/linear/raw");
	assert.equal(options.redirect, "error");
	assert.ok(options.signal instanceof AbortSignal);
	assert.deepEqual(result, {
		text: guide,
		primary: "#5e6ad2",
		canvas: "#010102",
		ink: "#f7f8f8",
	});
});

test("alternate keys and www prefix in the front matter are supported", async () => {
	const text = guide
		.replace("linear.app", "www.linear.app")
		.replace("primary:", "brand-green:")
		.replace("canvas:", "bg-base:")
		.replace("ink:", "text-base:")
		.replaceAll("\n", "\r\n");
	const result = await downloadDesign(site, async () => reply(text));
	assert.equal(result.primary, "#5e6ad2");
	assert.equal(result.text, text);
});

test("invalid selection makes no request", async () => {
	let calls = 0;
	await assert.rejects(
		downloadDesign({ ...site, id: "../x" }, async () => {
			calls++;
		}),
		/ID/,
	);
	assert.equal(calls, 0);
});

test("rejects redirects, network errors, HTML, invalid UTF-8, wrong site and malformed tokens", async () => {
	for (const [request, reason] of [
		[async () => new Response(null, { status: 302 }), /302/],
		[
			async () => {
				throw new Error("offline");
			},
			/download/,
		],
		[async () => reply(guide, "text/html"), /Markdown/],
		[async () => reply("<html>"), /YAML/],
		[async () => reply(Buffer.from([255])), /UTF-8/],
		[
			async () => reply(guide.replace("linear.app", "linear.app.evil.test")),
			/domain/,
		],
		[async () => reply(guide.replace("ink:", "ink: [")), /YAML/],
		[async () => reply(guide.replace("#010102", "#010102 <tag>")), /color/],
		[async () => reply(guide.replace("primary:", "missing:")), /color/],
	])
		await assert.rejects(downloadDesign(site, request), reason);
});

test("stops a streamed download over 256 KiB without trusting Content-Length", async () => {
	let cancelled = false;
	let remaining = 8;
	const stream = new ReadableStream({
		pull(controller) {
			if (remaining-- > 0) controller.enqueue(new Uint8Array(64 * 1024));
			else controller.close();
		},
		cancel() {
			cancelled = true;
		},
	});
	await assert.rejects(
		downloadDesign(site, async () => reply(stream)),
		/256/,
	);
	assert.ok(cancelled);
});
