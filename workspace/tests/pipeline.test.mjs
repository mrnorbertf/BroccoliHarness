import assert from "node:assert/strict";
import test from "node:test";
import { failureSummary, pipeline, taskTitle } from "../src/pipeline.mjs";

const project = "/project";
const task = {
	id: "first",
	state: "failed",
	stage: "verify",
	checkout: project,
	events: [{ stage: "verify", action: "verify" }],
	runs: [{}],
	waiting: [],
};
const second = { ...task, id: "second", state: "integrate", checkout: "/worker" };
function describe(first) {
	return pipeline({ project, tasks: [second, { ...task, ...first }] }).map((t) => t.flow);
}

test("the destination, not list order, determines which task needs action", () => {
	const [waiting, failed] = describe({});
	assert.equal(waiting.blockedBy, "first");
	assert.equal(waiting.group, "Waiting");
	assert.equal(waiting.phase, "Integrate");
	assert.equal(failed.phase, "Verify");
	assert.equal(failed.checkFailed, true);
	for (const state of ["stopped", "verifying", "review", "manualBlocked"]) {
		assert.equal(describe({ state })[0].blockedBy, "first");
	}
	for (const props of [
		{ state: "done" },
		{ checkout: "/other" },
		{ readOnly: true },
		{ state: "backlog" },
	]) {
		assert.equal(describe(props)[0].blockedBy, null);
	}
});

test("only a failed verification in the destination is labelled as such", () => {
	for (const props of [
		{ events: [] },
		{ checkout: "/worker" },
		{ events: [{ action: "resume", stage: "verify" }] },
	]) {
		assert.equal(describe(props)[1].checkFailed, false);
	}
	assert.equal(describe({ state: "stopped" })[1].ready, true);
	assert.equal(describe({ state: "unknown" })[1].phase, null);
	assert.equal(describe({ state: "done" })[1].tracked, true);
	assert.equal(describe({ state: "done", runs: [] })[1].tracked, false);
});

test("diagnostics prefer actionable lines and long briefs keep their criteria", () => {
	assert.equal(
		failureSummary("npm warn deprecated\nCode style issues found in 7 files."),
		"Formatting issues in 7 files.",
	);
	assert.equal(failureSummary("setup\nerror TS2322: wrong type"), "error TS2322: wrong type");
	assert.ok(failureSummary("x".repeat(500)).length <= 180);
	const rest = "Keep the original files after restoring a new version.".repeat(3);
	assert.deepEqual(taskTitle({ title: "P0 · Restore the film. " + rest }), {
		priority: "P0",
		heading: "Restore the film",
		rest,
	});
});
