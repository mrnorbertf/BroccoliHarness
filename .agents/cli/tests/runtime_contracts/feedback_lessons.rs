use crate::support::{command, native, observe, put, repo};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn fixture() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "package.json", "{\"version\":\"0.4.0\"}\n");
    put(
        temp.path(),
        ".work/lesson.yaml",
        "version: 1\nchange: lesson\nstage: verify\nhistory: []\n",
    );
    temp
}
fn run(root: &Path, rust: bool, args: &[&str], code: i32) -> String {
    let mut cmd = Command::new(if rust { native() } else { "node" });
    if rust {
        cmd.arg("feedback");
    } else {
        cmd.arg(repo().join(".agents/scripts/feedback.mjs"));
    }
    command(cmd.current_dir(root).args(args), code)
}
fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn both_feedback_clis_accept_lessons_and_keep_text_local() {
    let temp = fixture();
    let root = temp.path();
    run(
        root,
        false,
        &[
            "add",
            "lesson",
            "friction",
            "legacy-note",
            "Legacy plain observation",
        ],
        0,
    );
    run(
        root,
        true,
        &[
            "add",
            "lesson",
            "friction",
            "private-pattern",
            "Private observation",
            "--cause",
            "Private cause",
            "--proposal",
            "Private proposal",
        ],
        0,
    );
    let review = run(root, false, &["review"], 0);
    assert!(review.contains("Legacy plain observation"));
    assert!(
        regex::Regex::new(
            r"(?s)Private observation.*Cause · Private cause.*Proposal · Private proposal"
        )
        .unwrap()
        .is_match(&review)
    );
    run(root, false, &["export"], 0);
    let snapshot = read(root, ".work/feedback-export.json");
    assert!(
        !regex::Regex::new("(?i)private|lesson|cause|proposal|legacy")
            .unwrap()
            .is_match(&snapshot)
    );
    let expected = json!({"version":1,"tasks":1,"groups":[{"signal":"note.friction","stage":"all","events":2,"tasks":1}]});
    assert_eq!(serde_json::from_str::<Value>(&snapshot).unwrap(), expected);
    let receiver = fixture();
    run(
        receiver.path(),
        true,
        &["connect", root.to_str().unwrap()],
        0,
    );
    let output = run(receiver.path(), true, &["collect"], 0);
    assert!(
        !regex::Regex::new("(?i)private|legacy")
            .unwrap()
            .is_match(&output)
    );
    assert_eq!(
        serde_json::from_str::<Value>(&read(receiver.path(), ".work/feedback-imports/1.json"))
            .unwrap(),
        expected
    );
}

#[test]
fn lesson_options_require_one_short_cause_and_proposal_before_writing() {
    let temp = fixture();
    let oversized = "x".repeat(241);
    for options in [
        &["--cause", "A cause"][..],
        &["--proposal", "A proposal"],
        &["--cause", "First", "--cause", "Second"],
        &["--cause", " ", "--proposal", "A proposal"],
        &["--cause", "A cause", "--proposal", "Two\nlines"],
        &["--cause", &oversized, "--proposal", "A proposal"],
    ] {
        let args = [
            &["add", "lesson", "failure", "test-failure", "Checks failed"][..],
            options,
        ]
        .concat();
        run(temp.path(), false, &args, 1);
    }
    assert!(!temp.path().join(".work/feedback.jsonl").exists());
}

#[test]
fn workflow_reminders_request_lessons_on_setbacks_and_recovered_completion() {
    let temp = fixture();
    let root = temp.path();
    let output = observe(
        root,
        r#"
        import {readFileSync} from 'node:fs';
        import {recordFeedback} from './.agents/scripts/feedback.mjs';
        const actions=JSON.parse(readFileSync(0,'utf8'));
        process.chdir(process.env.BROCCOLI_FIXTURE_ROOT);
        const task={change:'lesson',stage:'verify',history:[]};
        let text='';
        const write=process.stdout.write;
        process.stdout.write=chunk=>{text+=String(chunk);return true;};
        try {
            for(const [action,status,pattern] of actions) {
                task.history.push({at:'2026-12-20T01:02:03.000Z',stage:'verify',action,status,result:'Private workflow result'});
                recordFeedback(task,pattern??undefined);
            }
        } finally {process.stdout.write=write;}
        console.log(JSON.stringify(text));
    "#,
        json!([
            ["verify", "active", "verify.passed"],
            ["verify", "blocked", "verify.preflight"],
            ["resume", "active"],
            ["verify", "blocked", "verify.isolation"],
            ["resume", "active"],
            ["pass", "done"]
        ]),
    );
    let output = output.as_str().unwrap();
    assert_eq!(
        output
            .matches("--cause \"Cause\" --proposal \"Proposal\"")
            .count(),
        3
    );
    let journal = read(root, ".work/feedback.jsonl");
    assert!(!format!("{journal}{output}").contains("Private workflow result"));
    run(root, false, &["export"], 0);
    let snapshot = read(root, ".work/feedback-export.json");
    assert_eq!(journal.matches("\"pattern\":\"verify.failed\"").count(), 2);
    assert!(run(root, false, &["report"], 0).contains("verify.preflight"));
    assert!(journal.contains("verify.preflight") && journal.contains("verify.isolation"));
    assert!(!snapshot.contains("verify.preflight") && !snapshot.contains("verify.isolation"));
    let state: Value = serde_json::from_str(&snapshot).unwrap();
    let row = state["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["signal"] == "verify.failed")
        .unwrap();
    assert_eq!(row["events"], 2);
}
