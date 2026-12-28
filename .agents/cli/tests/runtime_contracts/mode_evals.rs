use crate::support::{observe, repo};
use serde_json::{Value, json};

pub fn eval(function: &str, args: Value) -> Value {
    observe(
        repo(),
        r#"
        import { readFileSync } from 'node:fs';
        import { correction, diagnostic, failureId, report, retryContext, verdict } from './scripts/mode-evals.mjs';
        const {function: name, args} = JSON.parse(readFileSync(0, 'utf8'));
        try {
            const result = {correction, diagnostic, failureId, report, retryContext, verdict}[name](...args);
            console.log(JSON.stringify(result ?? null));
        } catch (e) { console.log(JSON.stringify({error: e.message})); }
    "#,
        json!({"function":function,"args":args}),
    )
}

fn report(rows: &[Value]) -> Value {
    eval("report", json!([rows]))
}
fn sample(mode: &str) -> Value {
    let stages = ["diagnose", "design", "implement", "verify", "deliver"];
    let roles: &[&str] = match mode {
        "team" => &["implementer", "architect", "implementer", "qa"],
        "auto" => &["implementer", "lead", "lead"],
        _ => &["", "lead", "lead"],
    };
    let mut sessions = Vec::new();
    let mut required = Vec::new();
    for (i, &role) in roles.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
        let assigned = role != "lead";
        let agent = if assigned {
            format!("{role}{i}")
        } else {
            role.to_owned()
        };
        sessions.push(json!({
            "stage":stages[i],"agent":agent,"role":role,"assigned":assigned,"work":"candidate","finish":"candidate",
            "elapsedMs":5,"exit":0,"ok":true,"prompt":format!("role{i}"),"uncached":7,
            "usage":{"inputTokens":9,"cachedInputTokens":2,"outputTokens":3},
        }));
        if assigned {
            required.push(json!({"stage":stages[i],"role":role}));
        }
    }
    json!({
        "task":"example","input":"seed","grader":"suite","prompt":"brief","model":"model","effort":"low",
        "mode":mode,"sessions":sessions,"required":required,"status":"done","elapsedMs":35,"costUsd":null,"revision":"candidate",
        "phases":stages.map(|stage| json!({"stage":stage,"elapsedMs":7,"ok":true})),
        "checks":{"baseline":2,"passed":2,"full":true,"isolated":true,"delivered":"candidate"},
    })
}

fn matrix() -> Vec<Value> {
    ["solo", "auto", "team"].map(sample).to_vec()
}
fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
fn remove(value: &mut Value, field: &str) {
    value.as_object_mut().unwrap().remove(field);
}
fn extend(value: &mut Value, other: Value) {
    value
        .as_object_mut()
        .unwrap()
        .extend(other.as_object().unwrap().clone());
}
fn accepted(value: &Value) -> bool {
    value["accepted"] == true
}

#[test]
fn completed_mode_runs_record_comparable_prompts_roles_acceptance_and_costs() {
    let mut rows = matrix();
    rows[1]["costUsd"] = json!(0.25);
    let data = report(&rows);
    assert!(
        list(&data["attempts"])
            .iter()
            .all(|r| accepted(r) && r["comparable"] == true)
    );
    let totals = &data["totals"];
    assert_eq!(totals[1]["costPerAcceptedUsd"], json!(0.25));
    assert!(totals[0]["costPerAcceptedUsd"].is_null());
    assert_eq!(
        list(totals)
            .iter()
            .map(|r| r["uncached"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [14, 21, 28]
    );
    assert_eq!(totals[2]["cached"], 8);
    assert_eq!(totals[2]["output"], 12);
    assert_eq!(data["attempts"][2]["sessions"][3]["role"], "qa");
    for key in ["input", "grader", "prompt", "model", "effort"] {
        let mut trial = matrix();
        trial[1][key] = json!("different");
        assert!(
            list(&report(&trial)["attempts"])
                .iter()
                .all(|r| r["comparable"] == false && !accepted(r))
        );
    }
}

#[test]
fn incomplete_or_failed_mode_runs_cannot_count_as_accepted() {
    let mutations: [fn(&mut Value); 11] = [
        |r| extend(r, json!({"status":"failed","reason":"verify"})),
        |r| r["status"] = json!("incomplete"),
        |r| r["checks"]["delivered"] = json!("other"),
        |r| r["checks"]["full"] = json!(false),
        |r| r["checks"]["isolated"] = json!(false),
        |r| r["checks"]["passed"] = json!(1),
        |r| {
            r["phases"].as_array_mut().unwrap().pop();
        },
        |r| remove(&mut r["sessions"][0], "finish"),
        |r| r["sessions"][3]["work"] = json!("old"),
        |r| {
            for key in ["sessions", "required"] {
                r[key].as_array_mut().unwrap().pop();
            }
        },
        |r| r["sessions"][0]["exit"] = json!(1),
    ];
    for mutate in mutations {
        let mut rows = matrix();
        mutate(&mut rows[2]);
        let data = report(&rows);
        assert_eq!(data["totals"][2]["accepted"], 0);
        assert!(data["attempts"][2]["reason"].is_string());
    }
    let mut rows = matrix();
    rows[0]["costUsd"] = json!(0.25);
    let mut failed = rows[0].clone();
    extend(
        &mut failed,
        json!({"status":"failed","reason":"timeout","costUsd":0.10}),
    );
    rows.push(failed);
    let data = report(&rows);
    assert_eq!(data["attempts"][3]["reason"], "timeout");
    assert_eq!(data["totals"][0]["attempts"], 2);
    assert_eq!(data["totals"][0]["accepted"], 1);
    assert_eq!(data["totals"][0]["costPerAcceptedUsd"], json!(0.35));
}

#[test]
fn preparation_and_unmatched_trials_stay_visible_outside_matched_totals() {
    let mut rows = matrix();
    let mut unmatched = rows[0].clone();
    extend(&mut unmatched, json!({"input":"other","costUsd":99}));
    rows.push(unmatched);
    let data = report(&rows);
    assert_eq!(list(&data["attempts"]).len(), 4);
    assert_eq!(data["totals"][0]["elapsedMs"], 35);
    assert_eq!(data["totals"][0]["uncached"], 14);
    for status in ["prepared", "incomplete"] {
        let mut rows = matrix();
        extend(
            &mut rows[2],
            json!({"status":status,"phases":[],"sessions":[]}),
        );
        assert!(
            list(&report(&rows)["totals"])
                .iter()
                .all(|t| t["attempts"] == 0)
        );
    }
}

#[test]
fn compact_solo_records_red_baseline_at_implementation() {
    let mut rows = matrix();
    rows[0]["entry"] = json!("implement");
    rows[0]["phases"].as_array_mut().unwrap().drain(..2);
    rows[0]["sessions"].as_array_mut().unwrap().remove(0);
    assert!(accepted(&report(&rows)["attempts"][0]));
    remove(&mut rows[0]["checks"], "baseline");
    assert!(!accepted(&report(&rows)["attempts"][0]));
}

#[test]
fn reviewer_must_be_independent_and_verify_same_candidate() {
    let mut rows = matrix();
    let mut reviewer = rows[2]["sessions"][3].clone();
    extend(&mut reviewer, json!({"role":"reviewer","agent":"reviewer"}));
    rows[2]["sessions"].as_array_mut().unwrap().push(reviewer);
    rows[2]["required"]
        .as_array_mut()
        .unwrap()
        .push(json!({"role":"reviewer","stage":"verify"}));
    assert!(accepted(&report(&rows)["attempts"][2]));
    for agent in [
        json!("lead"),
        rows[2]["sessions"][2]["agent"].clone(),
        rows[2]["sessions"][3]["agent"].clone(),
    ] {
        rows[2]["sessions"][4]["agent"] = agent;
        assert!(!accepted(&report(&rows)["attempts"][2]));
    }
    for (note, outcome) in [
        ("BLOCKED details", json!("declined")),
        ("No verdict", json!("format")),
        ("APPROVED details", Value::Null),
    ] {
        assert_eq!(eval("verdict", json!(["verify", note])), outcome);
    }
}

#[test]
fn missing_and_inconsistent_token_counts_remain_unavailable_without_changing_delivery() {
    for usage in [
        Value::Null,
        json!({"inputTokens":9,"cachedInputTokens":10}),
        json!({"inputTokens":10,"cachedInputTokens":2,"outputTokens":1.5}),
    ] {
        let mut rows = matrix();
        rows[0]["sessions"][0]["usage"] = usage;
        let data = report(&rows);
        assert!(accepted(&data["attempts"][0]));
        for key in ["uncached", "cached", "output"] {
            assert!(data["totals"][0][key].is_null());
        }
    }
}

fn qa_decline() -> Value {
    let mut row = sample("team");
    extend(
        &mut row,
        json!({"entry":"diagnose","status":"failed","reason":"verify-qa-declined"}),
    );
    row["phases"].as_array_mut().unwrap().pop();
    row["phases"][3]["ok"] = json!(false);
    remove(&mut row, "revision");
    for key in ["delivered", "full", "isolated"] {
        remove(&mut row["checks"], key);
    }
    row["sessions"][3]["ok"] = json!(false);
    row["diagnostic"] = eval("diagnostic", json!(["BLOCKED reset stale-state"]));
    row["failureId"] = eval("failureId", json!([row]));
    row
}

#[test]
fn capture_a_private_qa_failure_diagnostic() {
    let row = qa_decline();
    assert_eq!(
        row["diagnostic"],
        json!({"check":"reset","cause":"stale-state"})
    );
    for (note, expected) in [
        ("BLOCKED reset", json!({"check":"reset","cause":null})),
        (
            "BLOCKED reset /private/raw.log",
            json!({"check":"reset","cause":null}),
        ),
        (
            "BLOCKED unknown stale-state",
            json!({"check":null,"cause":"stale-state"}),
        ),
        ("BLOCKED", json!({"check":null,"cause":null})),
    ] {
        assert_eq!(eval("diagnostic", json!([note])), expected);
        assert_eq!(eval("verdict", json!(["verify", note])), "declined");
    }
    let mut rows = matrix();
    rows[2] = row;
    let data = report(&rows);
    let attempt = &data["attempts"][2];
    assert_eq!(attempt["reason"], "verify-qa-declined");
    assert!(!accepted(attempt));
    assert!(attempt.get("diagnostic").is_none());
    assert!(!data["attempts"].to_string().contains("stale-state"));
}

#[test]
fn retry_reported_qa_objection_on_fresh_candidate() {
    let row = qa_decline();
    let mut current = sample("team");
    current["entry"] = json!("diagnose");
    let retry = eval("retryContext", json!([row, current]));
    assert_eq!(retry["id"], row["failureId"]);
    let impl_record = &current["sessions"][2];
    let qa = &current["sessions"][3];
    let mut reviewer = qa.clone();
    reviewer["role"] = json!("reviewer");
    let impl_note = eval("correction", json!([impl_record, retry]));
    let qa_note = eval("correction", json!([qa, retry]));
    assert!(impl_note.as_str().unwrap().to_lowercase().contains("reset"));
    assert!(qa_note.as_str().unwrap().to_lowercase().contains("reset"));
    assert_ne!(impl_note, qa_note);
    assert!(
        !regex::Regex::new("(?i)stale-state|declined|BLOCKED")
            .unwrap()
            .is_match(qa_note.as_str().unwrap())
    );
    for record in [&current["sessions"][0], &current["sessions"][1], &reviewer] {
        assert_eq!(eval("correction", json!([record, retry])), "");
    }
    for (note, record, expected) in [
        ("APPROVED", qa, json!("format")),
        ("APPROVED keyboard", qa, json!("format")),
        ("BLOCKED reset stale-state", qa, json!("declined")),
        ("APPROVED reset", qa, Value::Null),
        ("APPROVED", &reviewer, Value::Null),
    ] {
        assert_eq!(
            eval("verdict", json!(["verify", note, record, retry])),
            expected
        );
    }

    current["retryOf"] = retry["id"].clone();
    current["recheck"] = retry["check"].clone();
    current["sessions"][3]["rechecked"] = retry["check"].clone();
    let result = |candidate: &Value| {
        let mut rows = matrix();
        rows[2] = row.clone();
        rows.push(candidate.clone());
        report(&rows)["attempts"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone()
    };
    let attempt = result(&current);
    assert_eq!(attempt["retryOf"], row["failureId"]);
    assert!(accepted(&attempt));
    assert!(
        !regex::Regex::new("reset|stale-state")
            .unwrap()
            .is_match(&attempt.to_string())
    );
    assert_eq!(current["recheck"], "reset");
    assert_eq!(current["sessions"][3]["rechecked"], "reset");
    let mut rows = matrix();
    rows.push(current.clone());
    assert!(!accepted(list(&report(&rows)["attempts"]).last().unwrap()));
    current["retryOf"] = json!("0".repeat(64));
    assert!(!accepted(&result(&current)));
    current["retryOf"] = retry["id"].clone();
    remove(&mut current["sessions"][3], "rechecked");
    assert!(!accepted(&result(&current)));
    current["sessions"][3]["rechecked"] = retry["check"].clone();
    current["sessions"][3]["finish"] = json!("previous-candidate");
    assert!(!accepted(&result(&current)));
}

#[test]
fn reject_stale_retry_controls_and_preserve_existing_replay_reports() {
    let row = qa_decline();
    let mut current = sample("team");
    current["entry"] = json!("diagnose");
    for key in [
        "task", "mode", "input", "prompt", "grader", "model", "effort", "entry", "required",
    ] {
        let mut different = current.clone();
        if key == "required" {
            different["required"].as_array_mut().unwrap().pop();
        } else {
            different[key] = json!("different");
        }
        assert!(
            eval("retryContext", json!([row, different]))["error"].is_string(),
            "{key}"
        );
    }
    for (key, value) in [
        ("failureId", "other"),
        ("reason", "verify-reviewer-declined"),
    ] {
        let mut invalid = row.clone();
        invalid[key] = json!(value);
        assert!(
            eval("retryContext", json!([invalid, current]))["error"].is_string(),
            "{key}"
        );
    }
    let mut legacy = row.clone();
    remove(&mut legacy, "diagnostic");
    remove(&mut legacy, "failureId");
    assert!(eval("retryContext", json!([legacy, current]))["error"].is_string());
    let mut no_cause = row.clone();
    no_cause["diagnostic"]["cause"] = Value::Null;
    no_cause["failureId"] = eval("failureId", json!([no_cause]));
    assert!(eval("retryContext", json!([no_cause, current]))["cause"].is_null());
    let mut no_check = row;
    no_check["diagnostic"]["check"] = Value::Null;
    no_check["failureId"] = eval("failureId", json!([no_check]));
    assert!(eval("retryContext", json!([no_check, current]))["error"].is_string());
    let mut controls: Vec<Value> = ["cards", "receipt", "workout"]
        .into_iter()
        .flat_map(|task| {
            matrix().into_iter().map(move |mut r| {
                r["task"] = json!(task);
                r
            })
        })
        .collect();
    legacy["task"] = json!("workout");
    controls[8] = legacy;
    let data = report(&controls);
    assert_eq!(list(&data["attempts"]).len(), 9);
    assert!(
        list(&data["attempts"])
            .iter()
            .all(|r| r["comparable"] == true)
    );
    assert_eq!(data["attempts"][8]["reason"], "verify-qa-declined");
    assert_eq!(
        list(&data["totals"])
            .iter()
            .map(|r| json!([r["attempts"], r["accepted"]]))
            .collect::<Vec<_>>(),
        json!([[3, 3], [3, 3], [3, 2]])
            .as_array()
            .unwrap()
            .as_slice()
    );
}

#[test]
fn a_retry_cannot_supply_a_missing_first_attempt() {
    let mut orphan = sample("team");
    extend(
        &mut orphan,
        json!({"retryOf":"0".repeat(64),"recheck":"reset"}),
    );
    orphan["sessions"][3]["rechecked"] = json!("reset");
    let mut rechecked = sample("team");
    rechecked["sessions"] = orphan["sessions"].clone();
    let mut rejected = sample("team");
    extend(
        &mut rejected,
        json!({"status":"failed","reason":"retry-controls","sessions":[],"phases":[]}),
    );
    let mut rows = matrix();
    for trial in [orphan, rechecked, rejected.clone()] {
        rows[2] = trial;
        let data = report(&rows);
        assert!(
            list(&data["attempts"])
                .iter()
                .all(|r| r["comparable"] == false && !accepted(r))
        );
        assert!(list(&data["totals"]).iter().all(|t| t["attempts"] == 0));
    }
    rows[2] = qa_decline();
    rows.push(rejected);
    let data = report(&rows);
    assert!(
        list(&data["attempts"])[..3]
            .iter()
            .all(|r| r["comparable"] == true)
    );
    assert_eq!(data["attempts"][3]["comparable"], false);
    assert_eq!(
        list(&data["totals"])
            .iter()
            .map(|r| json!([r["attempts"], r["accepted"]]))
            .collect::<Vec<_>>(),
        json!([[1, 1], [1, 1], [1, 0]])
            .as_array()
            .unwrap()
            .as_slice()
    );
}
