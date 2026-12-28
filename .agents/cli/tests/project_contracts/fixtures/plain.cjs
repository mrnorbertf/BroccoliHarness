#!/usr/bin/env node
const fs = require("node:fs");
const prompt = fs.readFileSync(0, "utf8");
if (fs.readdirSync(".").join() !== "item" || !prompt.includes("Fix item") ||
	/private|Current complete source|Your only task/.test(prompt) || !process.argv.includes("--ephemeral")) process.exit(1);
const kind = process.env.KIND;
if (kind === "hardlink") {
	fs.linkSync("item", "alias");
	fs.writeFileSync("item", "fixed");
} else if (kind === "link") {
	fs.unlinkSync("item");
	fs.symlinkSync("missing", "item");
} else fs.writeFileSync("item", kind === "retry" && fs.readFileSync("item", "utf8") === "partial" ?
	"fixed" : kind === "retry" ? "partial" : kind);
console.log(JSON.stringify({ type: "item.completed", item: { type: "agent_message", text: "Edited" } }));
console.log(JSON.stringify({ type: "turn.completed", usage: { input_tokens: 5, cached_input_tokens: 2, output_tokens: 1 } }));
