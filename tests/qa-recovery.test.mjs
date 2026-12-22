import assert from "node:assert/strict";
import test from "node:test";
import { observe, preview, qaHandoff, recover } from "../.agents/scripts/qa.mjs";
import { fixture } from "./scenario-fixture.mjs";

test("[qa-evidence-recovery] QA handoff reports current criterion evidence and gaps", t => {
	const { run, reject, put } = fixture(t, true);
	const view = () => JSON.parse(run("handoff", "--qa"));
	const cases = ["[demo] Case A", "[demo] Case B"];
	put(cases);
	assert.deepEqual(view().rows.map(row => row.source), ["gap", "gap"]);
	run("focused");
	run("pass", "Implemented");
	assert.match(view().rows[0].check, /Web checks · \[demo\] Case A/);
	run("back", "verify", "New attempt");
	run("observe", "Case B", "Visible in browser");
	run("work", "lead", "qa", "Private notes");
	run("finish", "lead", "APPROVED .work/secret");
	assert.equal(view().rows[1].source, "lead");
	assert.doesNotMatch(JSON.stringify(view()), /APPROVED|secret|Private/);
	run("focused");
	assert.equal(view().rows[0].source, "focused");
	put([]);
	assert.equal(view().rows[0].observation, null);
	reject("focused");
	put(cases);
	assert.equal(view().rows[0].source, "gap");
});

test("[qa-evidence-recovery] Missing evidence reopens verification on the same task", t => {
	const { run, reject, put } = fixture(t, true);
	run("pass", "Implemented");
	const view = () => JSON.parse(run("handoff", "--qa"));
	put(["[demo] Case A", "[demo] Case B"]);
	function review() {
		run("work", "peer", "reviewer", "Review current candidate");
		run("finish", "peer", "Looks good");
	}
	const first = view();
	run("work", "lead", "qa", "Ongoing");
	assert.match(reject("back", "verify", "Missing", "--missing", "Case B"), /Close all assignments/);
	run("cancel", "lead", "Stopped");
	run("back", "verify", "Missing result", "--missing", "Case B");
	assert.equal(view().revision, first.revision);
	assert.ok(view().attempt > first.attempt);
	review();
	run("back", "verify", "Repeat", "--missing", "Case A");
	assert.match(reject("verify", "Repeat", "--full"), /reviewer/);
	review();
	assert.match(reject("verify", "Focused"), /--full/);
	run("verify", "Checked", "--full");
	put(["[demo] Case B", "[demo] Case A"]);
	assert.match(reject("pass", "Stale"), /Candidate changed/);
	run("back", "verify", "Candidate changed");
	assert.match(reject("verify", "Repeat", "--full"), /reviewer/);
	review();
	run("verify", "Checked", "--full");
	assert.match(run("pass", "Delivered"), /done deliver/);
});

test("QA projects only current matches, lead observations and bounded gaps", () => {
	const state = { stage: "verify", status: "active", change: "demo", history: [] };
	assert.deepEqual(qaHandoff(state, "a").rows, []);
	state.scenarios = Array.from({ length: 40 }, (_, index) => "Case " + index);
	preview(state, "a", [{ name: "Case 1", test: "[demo] Case 1", suite: "Web checks",
		status: "passed", observation: "private", result: "APPROVED" }]);
	observe(state, "a", ["Case 0", "Visible"]);
	assert.throws(() => observe(state, "a", ["Case 2", ".work/private"]));
	const view = qaHandoff(state, "a");
	assert.equal(view.omitted, 8);
	assert.deepEqual(view.rows.slice(0, 3).map(row => row.source), ["lead", "focused", "gap"]);
	assert.doesNotMatch(JSON.stringify(view), /private|APPROVED/);
	state.history.push({ action: "back" });
	assert.ok(qaHandoff(state, "a").rows.every(row => row.source === "gap"));
});

test("Defect recovery requires a changed candidate and fresh verification after another return", t => {
	const { run, reject, put } = fixture(t, true);
	put(["[demo] Case A"]);
	run("pass", "Implemented");
	assert.match(reject("back", "verify", "Failure", "--defect", "Case B"), /--defect/);
	run("back", "implement", "Failure", "--defect", "Case B");
	run("pass", "No fix");
	run("back", "verify", "Another gap", "--missing", "Case A");
	assert.match(reject("verify", "Still broken", "--full"), /Fix the verified defect/);
	put(["[demo] Case B"]);
	run("back", "verify", "Recheck", "--missing", "Case B");
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Pending", "--full"), /Fix the verified defect/);
	put(["[demo] Case A", "[demo] Case B"]);
	run("work", "peer", "reviewer", "Inspect fix");
	run("finish", "peer", "Checked");
	run("verify", "Fixed", "--full");
	run("back", "deliver", "Reconsider");
	assert.match(reject("pass", "Stale"), /fresh independent review/);
});

test("Recovery accepts declared sensitive titles without publishing them", () => {
	const scenarios = ["Reset password", "Expire token"];
	const state = { change: "demo", stage: "verify", scenarios, history: [] };
	for (const title of scenarios)
		assert.equal(recover(state, "a", "implement", ["Reason", "--defect", title]).criterion, title);
	assert.equal(qaHandoff(state, "a").omitted, 2);
	assert.throws(() => recover(state, "a", "verify", ["Reason", "--missing", "Unknown"]));
	state.scenarios = [];
	assert.throws(() => recover(state, "a", "verify", ["Reason", "--missing", ".work/private"]));
});
