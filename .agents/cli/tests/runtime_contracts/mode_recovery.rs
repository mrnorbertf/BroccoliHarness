use crate::{
    mode_evals::eval,
    support::{observe, repo},
};
use serde_json::{Value, json};

fn mode_recovery(options: Value) -> Value {
    observe(
        repo(),
        r#"
        import { readFileSync } from 'node:fs';
        import { runRecovery } from './tests/fixtures/mode-recovery.mjs';
        const options = JSON.parse(readFileSync(0, 'utf8'));
        const cleanup = [];
        try {
            const row = runRecovery({ after(action) { cleanup.push(action); } }, options);
            console.log(JSON.stringify(row));
        } finally { for (const action of cleanup.reverse()) action(); }
    "#,
        options,
    )
}

fn with_controls(row: &Value, criteria: Value) -> Value {
    observe(
        repo(),
        r#"
        import { readFileSync } from 'node:fs';
        import { withControls } from './tests/fixtures/mode-recovery.mjs';
        const {row, criteria} = JSON.parse(readFileSync(0, 'utf8'));
        console.log(JSON.stringify(withControls(row, criteria ?? row.criteria)));
    "#,
        json!({"row":row,"criteria":criteria}),
    )
}

fn recover(kind: &str) -> Value {
    mode_recovery(json!({"kind":kind,"model":r#"
const fresh = prompt.includes("Independently recheck");
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate,
    process.env.KIND === "defect" && !fresh ? "partial" : "fixed");
const block = prompt.includes("as qa at verify") && process.env.KIND !== "defect" &&
    (!prompt.includes("Observed zero") || process.env.KIND === "exhaust");
const note = block ? "BLOCKED coverage missing-evidence" : "APPROVED Reset tested";
"#}))
}

fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
fn last(value: &Value) -> &Value {
    list(value).last().unwrap()
}
fn projected(value: &Value, key: &str) -> Vec<Value> {
    list(value).iter().map(|row| row[key].clone()).collect()
}

#[test]
fn verified_defect_reopens_implementation_and_invalidates_approval() {
    let mut row = recover("defect");
    assert_eq!(row["status"], "done", "{}", row["reason"]);
    assert_eq!(row["recovery"]["kind"], "defect");
    assert_ne!(row["recovery"]["revision"], row["revision"]);
    assert_eq!(
        projected(&row["recovery"]["failed"]["sessions"], "stage"),
        [json!("implement")]
    );
    assert_eq!(
        projected(&row["phases"], "stage"),
        ["diagnose", "design", "implement", "verify", "deliver"].map(Value::from)
    );
    assert!(row["checks"]["isolated"] == true && row["checks"]["full"] == true);
    let summary = with_controls(&row, Value::Null);
    assert_eq!(last(&summary["attempts"])["accepted"], true);
    assert_eq!(
        projected(&summary["totals"], "attempts"),
        [1, 1, 1].map(Value::from)
    );
    assert!(
        list(&with_controls(&row, json!("different-policy"))["attempts"])
            .iter()
            .all(|r| r["comparable"] == false)
    );
    assert_eq!(
        last(&summary["totals"])["output"],
        list(&row["sessions"]).len() + 1
    );
    row["input"] = json!("changed");
    assert_eq!(
        last(&with_controls(&row, Value::Null)["attempts"])["accepted"],
        false
    );
}

#[test]
fn verification_repeats_for_missing_evidence() {
    let row = recover("missing");
    assert_eq!(row["status"], "done", "{}", row["reason"]);
    assert_eq!(row["recovery"]["revision"], row["revision"]);
    assert_eq!(
        projected(&row["recovery"]["failed"]["sessions"], "stage"),
        [json!("verify")]
    );
    let qa = list(&row["sessions"])
        .iter()
        .find(|s| s["role"] == "qa")
        .unwrap();
    assert_ne!(
        row["recovery"]["failed"]["sessions"][0]["prompt"],
        qa["prompt"]
    );
    assert_eq!(row["observations"][0]["observation"], "Observed zero");
    let summary = with_controls(&row, Value::Null);
    assert_eq!(last(&summary["attempts"])["accepted"], true);
    assert!(
        !regex::Regex::new("Observed zero|Reset clears|diagnostic|missing-evidence")
            .unwrap()
            .is_match(&summary.to_string())
    );
}

#[test]
fn second_qa_rejection_exhausts_continuation() {
    let row = recover("exhaust");
    assert_eq!(row["reason"], "verify-qa-declined");
    assert_eq!(row["recovery"]["kind"], "missing");
    assert!(row["checks"].get("delivered").is_none());
    let summary = with_controls(&row, Value::Null);
    let totals = last(&summary["totals"]);
    assert_eq!(totals["attempts"], 1);
    assert_eq!(totals["accepted"], 0);
    assert_eq!(totals["elapsedMs"], row["elapsedMs"]);
    assert_eq!(
        totals["output"],
        list(&row["sessions"]).len() + list(&row["recovery"]["failed"]["sessions"]).len()
    );
}

fn schema() -> Value {
    json!({"criterion":"Response schema is stable","check":"Schema","source":"schema.test","observation":null})
}
fn reset() -> Value {
    json!({"criterion":"Reset clears the counter","check":"Reset","source":"counter.test","observation":null})
}
fn observed(mut value: Value, fact: &str) -> Value {
    value["observation"] = json!(fact);
    value
}
const PRIVATE: &str = "private-verbatim-gate-output";

fn gate(role: &str, first: &str, second: &str, rows: &[Value], updates: &[Value]) -> Value {
    mode_recovery(
        json!({"file":"auth-counter.js","scope":"api","rows":rows,"updates":updates,"model":format!(r#"
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate, "fixed");
const gate = prompt.includes("Your only task as {role} at verify:");
const qa = prompt.includes("Your only task as qa at verify:");
if (gate || qa) {{
    const assert = require("node:assert/strict");
    assert.ok(!prompt.includes("BLOCKED coverage missing-evidence."));
    assert.ok(prompt.includes("no trailing punctuation"));
    assert.ok(prompt.split("\n").includes(qa ? "BLOCKED <check> <cause>" : "BLOCKED <check> <cause> [index]"));
    assert.equal(prompt.split("\n").includes("BLOCKED coverage missing-evidence"), qa);
    if (gate) {{
        assert.ok(prompt.includes("1-based index"));
        assert.ok(prompt.includes('"index":2,"criterion":"Response schema is stable"'));
    }}
}}
const fresh = prompt.includes("Independently recheck");
const note = gate ? (fresh ? {second} : {first}) : "APPROVED Tested";
"#,first=json!(first),second=json!(second))}),
    )
}

#[test]
fn reviewer_retains_bounded_decline_without_leaking_raw_output() {
    let row = gate(
        "reviewer",
        &format!("BLOCKED permissions stale-state 1\n{PRIVATE}"),
        "APPROVED Rechecked",
        &[observed(reset(), "Observed zero"), schema()],
        &[observed(schema(), "Observed compatible response")],
    );
    assert_eq!(row["status"], "failed");
    assert_eq!(row["reason"], "verify-reviewer-declined");
    assert_eq!(
        row["diagnostic"],
        json!({"check":"permissions","cause":"stale-state","criterion":1})
    );
    assert!(row.get("recovery").is_none());
    let summary = with_controls(&row, Value::Null);
    assert_eq!(last(&summary["attempts"])["reason"], row["reason"]);
    assert!(
        !regex::Regex::new("diagnostic|stale-state|private-verbatim-gate-output|Observed zero")
            .unwrap()
            .is_match(&summary.to_string())
    );
    let mut legacy = row;
    legacy.as_object_mut().unwrap().remove("diagnostic");
    assert_eq!(
        last(&with_controls(&legacy, Value::Null)["attempts"]),
        last(&summary["attempts"])
    );
}

#[test]
fn contract_rejects_malformed_index_without_diagnostic() {
    let row = gate(
        "contract",
        "BLOCKED schema missing-evidence 02",
        "APPROVED Rechecked",
        &[observed(reset(), "Observed zero"), schema()],
        &[observed(schema(), "Observed compatible response")],
    );
    assert_eq!(row["reason"], "verify-contract-declined");
    assert!(row.get("diagnostic").is_none());
    assert!(row.get("recovery").is_none());
}

fn diagnose(note: &str, rows: &[Value]) -> Value {
    observe(
        repo(),
        r#"
        import { readFileSync } from 'node:fs';
        import { gateDiagnostic, missingTarget } from './scripts/mode-retry.mjs';
        const {note, rows} = JSON.parse(readFileSync(0, 'utf8'));
        const diagnostic=gateDiagnostic(note,2);
        console.log(JSON.stringify({diagnostic,target:missingTarget(diagnostic,rows)}));
    "#,
        json!({"note":note,"rows":rows}),
    )
}

#[test]
fn ambiguous_or_observed_criteria_do_not_instruct_recovery() {
    let rows = [observed(reset(), "Observed zero"), schema()];
    for note in [
        "BLOCKED contract missing-evidence 1",
        "BLOCKED schema unknown 1",
        "BLOCKED schema missing-evidence 0",
        "BLOCKED schema missing-evidence 3",
        "BLOCKED schema missing-evidence 2 reviewer",
        "BLOCKED schema missing-evidence 99999999999999999999",
    ] {
        assert!(diagnose(note, &rows).get("diagnostic").is_none(), "{note}");
    }
    assert!(
        diagnose("BLOCKED schema missing-evidence 1", &rows)
            .get("target")
            .is_none()
    );
    let singular = "BLOCKED schema missing-evidence";
    assert!(
        diagnose(singular, &[reset(), schema()])
            .get("target")
            .is_none()
    );
    assert_eq!(diagnose(singular, &rows)["target"], schema());
    assert!(
        diagnose(
            singular,
            &[
                observed(reset(), "Observed zero"),
                observed(schema(), "Observed compatible response")
            ]
        )
        .get("target")
        .is_none()
    );
}

#[test]
fn evidence_recovery_repeats_declining_gate_on_same_revision() {
    let rows = [observed(reset(), "Observed zero"), schema()];
    let update = observed(schema(), "Observed compatible response");
    let private = regex::Regex::new(
        "diagnostic|missing-evidence|private-verbatim-gate-output|Observed compatible response",
    )
    .unwrap();
    for (role, check, suffix) in [("reviewer", "coverage", ""), ("contract", "schema", " 2")] {
        let row = gate(
            role,
            &format!("BLOCKED {check} missing-evidence{suffix}\n{PRIVATE}"),
            "APPROVED Rechecked",
            &rows,
            std::slice::from_ref(&update),
        );
        assert_eq!(row["status"], "done", "{}", row["reason"]);
        let recovery = &row["recovery"];
        assert_eq!(recovery["kind"], "missing");
        assert_eq!(recovery["criterion"], schema()["criterion"]);
        assert_eq!(recovery["revision"], row["revision"]);
        assert_eq!(
            recovery["failed"]["reason"],
            format!("verify-{role}-declined")
        );
        assert_eq!(recovery["failed"]["observations"], json!(rows));
        let mut expected = json!({"check":check,"cause":"missing-evidence"});
        if role == "contract" {
            expected["criterion"] = json!(2);
        }
        assert_eq!(recovery["failed"]["diagnostic"], expected);
        let failed = last(&recovery["failed"]["sessions"]);
        let fresh = list(&row["sessions"])
            .iter()
            .find(|s| s["stage"] == "verify" && s["role"] == role)
            .unwrap();
        assert_eq!(failed["role"], role);
        assert_eq!(failed["work"], row["revision"]);
        assert_eq!(fresh["work"], row["revision"]);
        assert_ne!(failed["prompt"], fresh["prompt"]);
        assert_ne!(failed["agent"], fresh["agent"]);
        assert_eq!(row["observations"][1]["observation"], update["observation"]);
        assert!(row["checks"]["isolated"] == true && row["checks"]["full"] == true);
        assert!(
            list(&row["sessions"])
                .iter()
                .any(|s| s["stage"] == "verify" && s["role"] == "qa" && s["ok"] == true)
        );
        assert!(list(&row["sessions"]).iter().any(|s| s["stage"] == "verify"
            && s["role"] == "reviewer"
            && s["ok"] == true
            && s["agent"] != "lead"));
        assert_eq!(row["checks"]["delivered"], row["revision"]);
        let summary = with_controls(&row, Value::Null);
        assert_eq!(last(&summary["attempts"])["accepted"], true);
        assert_eq!(
            last(&summary["totals"])["output"],
            list(&row["sessions"]).len() + list(&recovery["failed"]["sessions"]).len()
        );
        assert!(!private.is_match(&summary.to_string()));
        let mut modified = row.clone();
        modified["criteria"] = json!("changed");
        assert_eq!(
            last(&with_controls(&modified, Value::Null)["attempts"])["accepted"],
            false
        );
        let mut spoofed = row;
        let attempt = &mut spoofed["recovery"];
        let other = if role == "contract" {
            "reviewer"
        } else {
            "contract"
        };
        attempt["failed"]["sessions"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap()["role"] = json!(other);
        attempt["failed"]["reason"] = json!(format!("verify-{other}-declined"));
        attempt.as_object_mut().unwrap().remove("fingerprint");
        attempt["fingerprint"] = eval("failureId", json!([attempt]));
        assert_eq!(
            last(&with_controls(&spoofed, Value::Null)["attempts"])["accepted"],
            false
        );
    }
}

#[test]
fn unrelated_probe_observation_cannot_resolve_selected_row() {
    let row = gate(
        "contract",
        "BLOCKED schema missing-evidence 2",
        "APPROVED Rechecked",
        &[reset(), schema()],
        &[observed(reset(), "Observed zero")],
    );
    assert_eq!(row["status"], "failed");
    assert_eq!(
        row["recovery"]["failed"]["reason"],
        "verify-contract-declined"
    );
    assert!(row["observations"][1]["observation"].is_null());
    assert!(
        !list(&row["sessions"])
            .iter()
            .any(|s| s["stage"] == "verify" && s["role"] == "contract")
    );
    assert!(row["checks"].get("full").is_none());
}

#[test]
fn explicit_second_gate_decline_exhausts_recovery() {
    let decline = "BLOCKED coverage missing-evidence";
    let row = gate(
        "reviewer",
        decline,
        decline,
        &[observed(reset(), "Observed zero"), schema()],
        &[observed(schema(), "Observed compatible response")],
    );
    assert_eq!(row["reason"], "verify-reviewer-declined");
    assert_eq!(row["recovery"]["failed"]["reason"], row["reason"]);
    assert_eq!(
        list(&row["sessions"])
            .iter()
            .filter(|s| s["stage"] == "verify" && s["role"] == "reviewer")
            .count(),
        1
    );
    assert!(row["checks"].get("delivered").is_none());
    assert_eq!(
        last(&with_controls(&row, Value::Null)["attempts"])["accepted"],
        false
    );
}
