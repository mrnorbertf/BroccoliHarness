
const assert = require("node:assert/strict");
const stage = prompt.match(/Your only task as \w+ at (\w+):/)[1];
const option = name => process.argv[process.argv.indexOf(name) + 1];
assert.equal(option("-m"), ["diagnose", "design"].includes(stage) ? "gpt-6.2-sol" : "gpt-6.3-astra");
assert.equal(option("-s"), stage === "implement" ? "workspace-write" : "read-only");
assert.ok(process.argv.includes('model_reasoning_effort="low"'));
const witness = "counter.js:1 | reset leaves 2 -> zero";
if (stage === "diagnose") assert.ok(prompt.includes("broken"));
if (stage === "design") {
	assert.equal(prompt.split(witness).length, 2);
	assert.ok(!prompt.includes("broken") && prompt.includes("Design boundaries"));
}
if (stage === "implement") fs.writeFileSync(candidate, prompt.includes("Independently recheck") ? "fixed" : "partial");
const note = stage === "diagnose" ? witness : "APPROVED Reset tested";
