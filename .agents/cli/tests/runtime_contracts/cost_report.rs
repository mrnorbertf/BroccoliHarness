use crate::support::{observe, repo};
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const ASTRA: &str = "gpt-6.3-astra";
const SOL: &str = "gpt-6.2-sol";

fn usage() -> Value {
    json!({"inputTokens": 1000000, "cachedInputTokens": 500000, "outputTokens": 10000})
}

fn arms(task: &str) -> Vec<Value> {
    ["plain", "solo", "auto", "team"]
        .into_iter()
        .map(|mode| {
            json!({
                "task":task,"mode":mode,"input":"inputs","prompt":"prompt","grader":"grader",
                "model":ASTRA,"effort":"low","status":"failed","checks":{"baseline":2,"passed":1},
                "elapsedMs":10,"sessions":[{"usage":usage()}],"diagnostic":"private details",
            })
        })
        .collect()
}

fn report(rows: &[Value]) -> Value {
    observe(
        repo(),
        r#"
        import {readFileSync} from 'node:fs';
        import {costReport} from './scripts/cost-report.mjs';
        try { console.log(JSON.stringify(costReport(JSON.parse(readFileSync(0,'utf8'))))); }
        catch (e) { console.log(JSON.stringify({error: e.message})); }
    "#,
        json!(rows),
    )
}

fn reject(rows: &[Value], expected: &str) {
    let out = report(rows);
    assert!(
        out["error"].as_str().unwrap_or("").contains(expected),
        "{out}"
    );
}

fn phase(stage: &str) -> Value {
    json!({"stage":stage,"ok":true,"elapsedMs":2})
}

fn mark_delivered(arm: &mut Value, entry: &str, stages: &[&str]) {
    for (field, value) in [
        ("status", json!("done")),
        ("entry", json!(entry)),
        ("revision", json!("candidate")),
        ("required", json!([])),
        (
            "phases",
            json!(stages.iter().copied().map(phase).collect::<Vec<_>>()),
        ),
        (
            "checks",
            json!({"baseline":2,"passed":2,"full":true,"isolated":true,"delivered":"candidate"}),
        ),
    ] {
        arm[field] = value;
    }
}

fn fields(actual: &Value, expected: Value) {
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&actual[key], value, "{key}");
    }
}

#[test]
fn cost_includes_unsuccessful_effort_and_separates_workflow_delivery() {
    let mut rows = arms("test");
    mark_delivered(
        &mut rows[1],
        "implement",
        &["implement", "verify", "deliver"],
    );
    rows[1]["sessions"] = json!([{
        "usage":usage(),"stage":"implement","ok":true,"agent":"lead","role":"lead",
        "assigned":false,"prompt":"arm prompt","exit":0,"elapsedMs":2
    }]);
    rows[2]["checks"]["passed"] = json!(2);
    rows[2]["reason"] = json!("verify-qa-declined");
    rows[2]["elapsedMs"] = json!(30);
    rows[2]["recovery"] =
        json!({"failed":{"sessions":[{"usage":usage(),"diagnostic":"private recovery"}]}});
    rows.extend(arms("second"));
    let result = report(&rows);
    fields(
        &result["modes"][0],
        json!({"workflowDelivered":null,"estimatedCreditsPerPrimaryAccepted":null}),
    );
    fields(
        &result["modes"][1],
        json!({"workflowDelivered":1,"estimatedCreditsPerPrimaryAccepted":230,"estimatedCreditsPerWorkflowDelivered":230}),
    );
    fields(
        &result["modes"][2],
        json!({
            "primaryAccepted":1,"workflowDelivered":0,"estimatedCreditsPerWorkflowDelivered":null,
            "elapsedMs":40,"sessions":3,"uncached":1500000,"cached":1500000,"output":30000,
            "estimatedCreditsPerPrimaryAccepted":345
        }),
    );
    assert_eq!(result["cases"][0]["modes"][2]["elapsedMs"], 30);
    assert_eq!(result["modes"][3]["estimatedCredits"], 230);
    assert!(result["billedCostUsd"].is_null());
    assert!(!result.to_string().contains("private"));
    let mut child = Command::new("node")
        .current_dir(repo())
        .arg("scripts/cost-report.mjs")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for row in &rows {
        writeln!(stdin, "{row}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        result
    );
}

#[test]
fn rejects_unmatched_or_duplicated_arms_and_preserves_missing_usage() {
    let mut rows = arms("test");
    reject(&rows[1..], "Unmatched");
    let mut duplicates = rows.clone();
    duplicates.push(rows[0].clone());
    reject(&duplicates, "Duplicate");
    for field in ["input", "prompt", "grader"] {
        let mut different = rows.clone();
        different[0][field] = json!("different");
        reject(&different, "Unmatched");
    }
    let mut different = rows.clone();
    different[0]["effort"] = json!("high");
    reject(&different, "Invalid");
    different = rows.clone();
    different[3]["criteria"] = json!("different");
    reject(&different, "criteria");
    rows[2]["checks"]["passed"] = json!(2);
    rows[2]["recovery"] = json!({"failed":{"sessions":[{}]}});
    fields(
        &report(&rows)["modes"][2],
        json!({
            "primaryAccepted":1,"sessions":2,"uncached":null,"cached":null,"output":null,
            "estimatedCredits":null,"estimatedCreditsPerPrimaryAccepted":null
        }),
    );
}

#[test]
fn requires_valid_primary_checks_and_consistent_positive_baseline_counts() {
    let mut rows = arms("test");
    for row in &mut rows {
        row["checks"]["passed"] = json!(2);
    }
    rows[1]["reason"] = json!("verify-boundary");
    rows[2]["reason"] = json!("verify-qa-declined");
    rows[3]["reason"] = json!("verify-contract-declined");
    let result = report(&rows);
    assert_eq!(
        result["modes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["primaryAccepted"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [0, 0, 1, 1]
    );
    rows[0]["status"] = json!("done");
    assert_eq!(report(&rows)["modes"][0]["primaryAccepted"], 1);
    rows[0]["checks"]["baseline"] = json!(3);
    reject(&rows, "Unmatched baseline check counts");
    rows[0]["checks"]["baseline"] = json!(0);
    assert_eq!(report(&rows)["modes"][0]["primaryAccepted"], 0);
}

#[test]
fn stage_costs_include_superseded_and_declined_sessions_once() {
    let mut rows = arms("test");
    rows[0]["sessions"] = json!([{"stage":"implement","usage":usage(),"elapsedMs":5}]);
    rows[3]["elapsedMs"] = json!(40);
    let mut incomplete = usage();
    incomplete["outputTokens"] = Value::Null;
    rows[3]["sessions"] = json!([
        {"stage":"verify","role":"qa","ok":true,"usage":usage(),"elapsedMs":8},
        {"stage":"verify","role":"reviewer","ok":false,"usage":incomplete},
        {"stage":"private stage","role":"private role","prompt":"hidden verdict","usage":usage(),"elapsedMs":7},
    ]);
    rows[3]["recovery"] = json!({"failed":{"sessions":[
        {"stage":"verify","role":"qa","ok":false,"usage":usage(),"elapsedMs":9},
        {"stage":"implement","role":"implementer","ok":true,"usage":usage(),"elapsedMs":6},
    ]}});
    let result = report(&rows);
    let plain = &result["cases"][0]["modes"][0];
    let team = &result["cases"][0]["modes"][3];
    fields(team, json!({"sessions":5,"elapsedMs":40}));
    assert_eq!(
        plain["byStageRole"],
        json!([
            {"stage":"implement","role":"plain","sessions":1,"supersededSessions":0,"sessionMs":5,
                "uncached":500000,"cached":500000,"output":10000,"estimatedCredits":115}
        ])
    );
    assert_eq!(
        team["byStageRole"],
        json!([
            {"stage":"implement","role":"implementer","sessions":1,"supersededSessions":1,"sessionMs":6,
                "uncached":500000,"cached":500000,"output":10000,"estimatedCredits":115},
            {"stage":"unknown","role":"unknown","sessions":1,"supersededSessions":0,"sessionMs":7,
                "uncached":500000,"cached":500000,"output":10000,"estimatedCredits":115},
            {"stage":"verify","role":"qa","sessions":2,"supersededSessions":1,"sessionMs":17,
                "uncached":1000000,"cached":1000000,"output":20000,"estimatedCredits":230},
            {"stage":"verify","role":"reviewer","sessions":1,"supersededSessions":0,"sessionMs":null,
                "uncached":500000,"cached":500000,"output":null,"estimatedCredits":null},
        ])
    );
    assert_eq!(result["modes"][3]["byStageRole"], team["byStageRole"]);
    let text = result.to_string();
    assert!(
        !text.contains("private") && !text.contains("hidden verdict"),
        "{text}"
    );
}

fn mixed(task: &str) -> Vec<Value> {
    let mut rows = arms(task);
    for row in &mut rows[1..] {
        row["planningModel"] = json!(SOL);
        row["criteria"] = json!("criteria");
        row["teamPrecheck"] = json!(true);
        row["sessions"] = json!([
            {"stage":"design","role":"architect","model":SOL,"usage":usage(),"elapsedMs":2},
            {"stage":"implement","role":"implementer","model":ASTRA,"usage":usage(),"elapsedMs":3},
        ]);
    }
    rows
}

fn failed_session(stage: &str, role: &str, model: &str, elapsed: u32) -> Value {
    json!({"stage":stage,"role":role,"model":model,"usage":usage(),"elapsedMs":elapsed})
}

#[test]
fn mixed_planning_costs_count_each_session_at_its_rate() {
    let mut rows = mixed("test");
    mark_delivered(
        &mut rows[1],
        "design",
        &["diagnose", "design", "implement", "verify", "deliver"],
    );
    for session in rows[1]["sessions"].as_array_mut().unwrap() {
        session.as_object_mut().unwrap().extend(json!({
            "ok":true,"agent":"lead","role":"lead","assigned":false,"prompt":"arm prompt","exit":0
        }).as_object().unwrap().clone());
    }
    rows[2]["recovery"] = json!({"failed":{"sessions":[
        failed_session("diagnose", "lead", SOL, 1), failed_session("implement", "implementer", ASTRA, 3)
    ]}});
    let result = report(&[rows.clone(), mixed("second")].concat());
    let trial = &result["cases"][0]["modes"];
    assert_eq!(trial[0]["estimatedCredits"], 115);
    fields(
        &trial[1],
        json!({"estimatedCredits":143.75,"estimatedCreditsPerPrimaryAccepted":143.75,"estimatedCreditsPerWorkflowDelivered":143.75}),
    );
    assert_eq!(trial[2]["estimatedCredits"], 287.5);
    fields(
        &result["modes"][1],
        json!({"estimatedCreditsPerPrimaryAccepted":287.5,"estimatedCreditsPerWorkflowDelivered":287.5}),
    );
    assert!(result["modes"][2]["estimatedCreditsPerPrimaryAccepted"].is_null());
    assert_eq!(
        result["creditEstimate"]["creditsPerMillionTokensByModel"],
        json!({
            (ASTRA):{"uncached":200,"cached":10,"output":1000}, (SOL):{"uncached":50,"cached":2.5,"output":250}
        })
    );
    let group = trial[2]["byStageRole"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            json!([
                g["stage"],
                g["model"],
                g["supersededSessions"],
                g["estimatedCredits"]
            ])
        })
        .collect::<Vec<_>>();
    assert_eq!(
        group,
        json!([
            ["design", SOL, 0, 28.75],
            ["diagnose", SOL, 1, 28.75],
            ["implement", ASTRA, 1, 230]
        ])
        .as_array()
        .unwrap()
        .as_slice()
    );
    rows[2]["checks"]["passed"] = json!(2);
    rows[2]["recovery"]["failed"]["sessions"][0]["usage"] = json!({});
    let unknown = report(&rows)["modes"][2].clone();
    fields(
        &unknown,
        json!({"estimatedCredits":null,"estimatedCreditsPerPrimaryAccepted":null}),
    );
    let implement = unknown["byStageRole"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["stage"] == "implement")
        .unwrap();
    assert_eq!(implement["estimatedCredits"], 230);
}

#[test]
fn mixed_reports_reject_incomplete_controls_and_mislabeled_sessions() {
    let mutations: [fn(&mut Vec<Value>); 9] = [
        |r| r[0]["planningModel"] = json!(SOL),
        |r| {
            r[3].as_object_mut().unwrap().remove("planningModel");
        },
        |r| r[3]["planningModel"] = json!(ASTRA),
        |r| r[0]["sessions"][0]["model"] = json!(SOL),
        |r| r[1]["sessions"][0]["model"] = json!(ASTRA),
        |r| r[1]["sessions"][1]["model"] = json!(SOL),
        |r| {
            r[1]["sessions"][0].as_object_mut().unwrap().remove("model");
        },
        |r| {
            r[1]["recovery"] =
                json!({"failed":{"sessions":[failed_session("diagnose","lead",ASTRA,1)]}})
        },
        |r| r.extend(arms("legacy")),
    ];
    for mutate in mutations {
        let mut rows = mixed("test");
        mutate(&mut rows);
        reject(&rows, "Invalid cost report planning controls");
    }
}
