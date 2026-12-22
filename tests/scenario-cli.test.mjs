import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import test from "node:test";
import { fixture } from "./scenario-fixture.mjs";

test("[scenario-evidence] Unrelated results stay blocked", (t) => {
	const { run, reject, put, report, specFile, spec } = fixture(t);
	put(["[other] Case A", "[demo] Unrelated"]);
	writeFileSync(specFile, spec.split("#### Scenario: Case B")[0]);
	assert.match(reject("verify", "One scenario removed"), /Scenario titles changed/);
	writeFileSync(specFile, spec);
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
	assert.match(run("pass", "Delivery"), /done deliver/);
});

test("[scenario-evidence] Manual observation is visible", (t) => {
	const { run, reject, put, report } = fixture(t);
	put(["[demo] Case A"]);
	assert.match(reject("verify", "Inspected manually"), /Case B/);
	run("resume", "Record the observation explicitly");
	assert.match(run("verify", "Case A executed", "--manual", "Case B=Observed B in the local app"), /active deliver/);
	assert.match(report(), /manual/i);
	assert.match(report(), /Observed B in the local app/);
	assert.match(report(), /Web checks/);
	assert.match(run("pass", "Delivery"), /done deliver/);
});

test("[solo-overhead] Compact Solo keeps evidence and recovery", (t) => {
	const { run, reject, put, specFile, spec } = fixture(t, true);
	run("block", "Interrupted");
	const blocked = run("status");
	assert.match(blocked, /Case B/);
	assert.match(blocked, /workflow resume demo/);
	run("resume", "Continue");
	writeFileSync(specFile, spec.split("#### Scenario: Case B")[0]);
	assert.match(reject("pass", "Lost B"), /Scenario titles changed/);
	writeFileSync(specFile, spec);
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
