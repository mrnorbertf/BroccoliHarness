import assert from "node:assert/strict";
import { join } from "node:path";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import test from "node:test";
import { fixture } from "./scenario-fixture.mjs";

test("[scenario-evidence] Unrelated results stay blocked", (t) => {
	const { project, run, reject, put, report, proposalFile, proposal, readGraph } = fixture(t);
	const graph = readGraph();
	for (const title of ["Case A", "Case B"]) {
		const scenario = graph.nodes.find(node => node.label === title);
		assert.ok(scenario, "Missing Graphify scenario " + title);
		assert.ok((graph.links ?? graph.edges).some(link => link.source === scenario.id && link.target === "proposal"));
	}
	put(["[other] Case A", "[demo] Unrelated"]);
	writeFileSync(proposalFile, proposal.split("### Scenario: Case B")[0]);
	assert.match(reject("verify", "One scenario removed"), /Changed proposal\.md|Scenario titles changed/);
	writeFileSync(proposalFile, proposal);
	assert.match(reject("verify", "The suite exited successfully"), /Case A/);
	assert.match(report(), /Case B/);
	assert.match(report(), /Blocked/);
	run("resume", "Retry with Case A covered");
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Case A executed", "--full"), /Case B/);
	run("resume", "Retry with both cases covered");
	put(["[demo] Case A", "[demo] Case B"]);
	assert.match(run("verify", "Both checks executed"), /active deliver/);
	assert.match(report(), /Web checks/);
	put(["[demo] Case A"]);
	assert.match(reject("pass", "Old evidence"), /Candidate changed/);
	run("back", "verify", "Candidate changed");
	assert.match(reject("verify", "Repeat checks on changed candidate"), /Case B/);
	run("resume", "Restored Case B coverage");
	put(["[demo] Case A", "[demo] Case B"]);
	run("verify", "Both checks executed");
	const path = join(project,".work/reports/demo",report().match(/graph-[0-9a-f]{16}\.json/)[0]);
	const original = JSON.parse(readFileSync(path));
	rmSync(path);
	assert.match(run("pass", "Delivery"), /done deliver/);
	assert.deepEqual(JSON.parse(readFileSync(path)),original);
});

test("[scenario-evidence] Manual observation is visible", (t) => {
	const { run, reject, put, report } = fixture(t);
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Inspected manually"), /Case B/);
	run("resume", "Record the observation explicitly");
	assert.match(reject("verify", "Manual alone", "--manual", "Case B=Observed B in the local app"), /Case B/);
	run("resume", "Restore case B and retain the extra observation");
	put(["[demo] Case A", "[demo] Case B"]);
	assert.match(run("verify", "Case A executed", "--manual", "Case B=Observed B in the local app"), /active deliver/);
	assert.match(report(), /manual/i);
	assert.match(report(), /Observed B in the local app/);
	assert.match(report(), /Web checks/);
	assert.match(run("pass", "Delivery"), /done deliver/);
});

test("[solo-overhead] Compact Solo keeps evidence and recovery", (t) => {
	const { run, reject, put, proposalFile, proposal } = fixture(t, true);
	run("block", "Interrupted");
	const blocked = run("status");
	assert.match(blocked, /Case B/);
	assert.match(blocked, /workflow resume demo/);
	run("resume", "Continue");
	writeFileSync(proposalFile, proposal.split("### Scenario: Case B")[0]);
	assert.match(reject("pass", "Lost B"), /Scenario titles changed/);
	writeFileSync(proposalFile, proposal);
	put(["[demo] Case A"]);
	run("pass", "Implemented");
	assert.match(reject("verify", "Incomplete"), /Case B/);
	run("resume", "Covered both");
	put(["[demo] Case A", "[demo] Case B"]);
	run("verify", "Both green");
	put(["[demo] Case A"]);
	assert.match(reject("pass", "Stale"), /Candidate changed/);
	put(["[demo] Case A", "[demo] Case B"]);
	assert.match(run("pass", "Deliver"), /done deliver/);
	assert.doesNotMatch(run("status"), /action: (work|finish)/);
});
