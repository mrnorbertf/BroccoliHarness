use crate::common::*;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tempfile::TempDir;

struct Task {
    _temp: TempDir,
    root: PathBuf,
}

impl Task {
    fn new(track: bool, mode: &str) -> Self {
        let (_temp, root) = project();
        if track {
            git(&root, &["init", "-b", "main"]);
            git(&root, &["add", "."]);
            git(&root, &["commit", "-m", "Fixture"]);
        }
        let task = Self { _temp, root };
        task.call(
            "start",
            &[
                "adaptive",
                "Fix a typo in README",
                "--worktree",
                "off",
                "--mode",
                mode,
                "--size",
                "small",
            ],
            0,
        );
        task
    }
    fn call(&self, action: &str, args: &[&str], status: i32) -> String {
        let mut cmd = vec!["workflow", action, "demo"];
        cmd.extend_from_slice(args);
        run(&self.root, &cmd, status)
    }
    fn state(&self) -> Value {
        state(&self.root, "demo")
    }
    fn handoff(&self) -> Value {
        serde_json::from_str(&self.call("handoff", &[], 0)).unwrap()
    }
    fn event(&self, values: Value, status: i32) -> String {
        self.call("event", &[&values.to_string()], status)
    }
}

mod adaptive_workflows {
    use super::*;
    #[test]
    fn replan_without_weakening_gates() {
        let task = Task::new(true, "solo");
        assert_eq!(task.state()["stage"], "implement");
        put(&task.root, "permissions.rs", "// new permission checks");
        assert!(task.call("pass", &["done"], 1).contains("replan"));
        task.call("replan", &["Permissions touched"], 0);
        let expanded = task.state();
        assert_eq!(expanded["adaptive"]["risk"], "high");
        assert!(
            expanded["roles"]
                .as_array()
                .unwrap()
                .contains(&json!("reviewer"))
        );
        assert!(
            expanded["adaptive"]["gates"]
                .as_array()
                .unwrap()
                .contains(&json!("permissions"))
        );
        assert_ne!(expanded["stage"], "implement");
        fs::remove_file(task.root.join("permissions.rs")).unwrap();
        task.call("replan", &["Permissions changed elsewhere"], 0);
        assert_eq!(
            task.state()["adaptive"]["gates"],
            expanded["adaptive"]["gates"]
        );
        assert_eq!(task.state()["mode"], "solo");
    }

    #[test]
    fn replay_client_events_safely() {
        let task = Task::new(true, "solo");
        let h = task.handoff();
        let base = json!({"stage":h["stage"],"attempt":h["attempt"],"revision":h["revision"],"id":"worker:1","agent":"lead","action":"work","role":"implementer","result":"Fix typo"});
        let emit = |patch: Value, status| {
            let mut value = base.clone();
            value
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            task.event(value, status)
        };
        emit(json!({}), 0);
        assert!(emit(json!({}), 0).contains("Already recorded"));
        assert!(emit(json!({"result":"changed"}), 1).contains("Conflicting"));
        assert!(emit(json!({"action":"pass","id":"early"}), 1).contains("Close all"));
        emit(
            json!({"action":"finish","id":"worker:2","result":"Fixed typo"}),
            0,
        );
        assert!(emit(json!({"action":"stop","id":"stop"}), 1).contains("Unsupported"));
        assert!(emit(json!({"action":"pass","id":"old","revision":"old"}), 1).contains("revision"));
        let mut advance =
            json!({"action":"pass","id":"complete","result":"Checked typo","agent":"specialist"});
        assert!(emit(advance.clone(), 1).contains("Only the lead"));
        advance["agent"] = json!("lead");
        emit(advance.clone(), 0);
        let accepted = task.state();
        assert!(emit(advance.clone(), 0).contains("Already recorded"));
        assert_eq!(accepted["stage"], "verify");
        assert_eq!(accepted["history"].as_array().unwrap().len(), 4);
        let mut conflicting = advance.clone();
        conflicting["result"] = json!("Changed outcome");
        assert!(emit(conflicting, 1).contains("Conflicting"));
        advance["id"] = json!("again");
        assert!(emit(advance, 1).contains("Stale"));
        assert_eq!(task.state(), accepted);
        task.call("block", &["Missing dependency"], 0);
        assert_eq!(task.handoff()["last"], "Missing dependency");
        task.call("resume", &["Restored dependency"], 0);
        assert_eq!(task.state()["stage"], "verify");
    }
}

#[test]
fn adaptive_manual_planning_works_before_git_initialization() {
    let task = Task::new(false, "solo");
    task.call("pass", &["Checked typo"], 0);
    assert_eq!(task.state()["stage"], "verify");
}

#[test]
fn late_outcomes_cannot_close_a_restarted_client_or_manual_review() {
    let task = Task::new(true, "auto");
    for _ in 0..8 {
        if task.handoff()["stage"] == "verify" {
            break;
        }
        task.call("pass", &["Checked stage"], 0);
    }
    let h = task.handoff();
    assert_eq!(h["stage"], "verify");
    let send = |id: &str, action: &str, launch: Option<&str>, role: &str, status| {
        let mut value = json!({"stage":h["stage"],"attempt":h["attempt"],"revision":h["revision"],"id":id,"action":action,"agent":"alice","role":role,"result":"Reviewed"});
        if let Some(launch) = launch {
            value["launchId"] = json!(launch);
        }
        task.event(value, status)
    };
    send("first", "work", None, "reviewer", 0);
    send("cancel", "cancel", None, "reviewer", 0);
    send("second", "work", None, "reviewer", 0);
    assert!(send("late", "finish", None, "reviewer", 1).contains("launchId"));
    assert!(send("stale", "cancel", Some("first"), "reviewer", 1).contains("launchId"));
    assert!(send("qa", "finish", Some("second"), "qa", 1).contains("role differs"));
    send("valid", "finish", Some("second"), "reviewer", 0);
    task.call("work", &["alice", "reviewer", "Manual retry"], 0);
    assert!(send("late-again", "finish", Some("second"), "reviewer", 1).contains("client launch"));
    task.call("cancel", &["alice", "Withdrawn"], 0);
}

mod adaptive_execution {
    use super::*;

    #[test]
    fn execution_records_observed_usage_and_timing() {
        let task = Task::new(true, "solo");
        let h = task.handoff();
        let usage = json!({"model":"gpt-5","inputTokens":10,"cachedInputTokens":7,"outputTokens":4,"waitMs":0,"elapsedMs":15,"costUsd":0.02});
        let mut event = json!({"stage":h["stage"],"attempt":h["attempt"],"revision":h["revision"],"id":"turn-1","action":"block","result":"Dependency unavailable","usage":usage});
        for (key, bad) in [
            ("model", json!("raw text")),
            ("inputTokens", json!(1)),
            ("waitMs", json!(-1)),
            ("costUsd", json!("0")),
            ("outputTokens", json!(1.5)),
            ("transcript", json!("secret")),
        ] {
            let mut invalid = event.clone();
            invalid["usage"][key] = bad;
            assert!(task.event(invalid, 1).contains("usage"));
        }
        task.event(event.clone(), 0);
        event["usage"] = Value::Object(
            usage
                .as_object()
                .unwrap()
                .clone()
                .into_iter()
                .rev()
                .collect(),
        );
        assert!(task.event(event.clone(), 0).contains("Already recorded"));
        event["usage"]["waitMs"] = json!(1);
        assert!(task.event(event.clone(), 1).contains("Conflicting"));
        assert_eq!(
            task.state()["history"].as_array().unwrap().last().unwrap()["usage"],
            usage
        );
        task.call("resume", &["Restored dependency"], 0);
        event["id"] = json!("turn-2");
        event["attempt"] = task.handoff()["attempt"].clone();
        event["usage"] = json!({"inputTokens":3,"outputTokens":1});
        task.event(event, 0);
        task.call("report", &[], 0);
        let report = read(&task.root, ".work/reports/demo/report.md");
        assert!(report.contains("gpt-5 | 10 | 7 | 4 | 0 | 15 | 0.02"));
        assert!(report.contains("13 | 7 (partial) | 5 | 0 (partial)"));
    }
}

mod planner {
    use super::*;
    fn start(extra: &[&str]) -> Task {
        let (_temp, root) = project();
        let task = Task { _temp, root };
        let mut args = vec!["adaptive", "Fix concurrent writes", "--worktree", "off"];
        args.extend_from_slice(extra);
        task.call("start", &args, 0);
        task
    }

    mod adaptive_execution {
        use super::*;
        #[test]
        fn adaptive_start_records_the_planner_recommendation_before_applying_overrides() {
            let task = start(&[
                "--source",
                "agent",
                "--mode",
                "solo",
                "--size",
                "small",
                "--route",
                "improvement",
                "--reason",
                "Owner requested a local refactor",
            ]);
            let initial = task.state();
            let plan = &initial["adaptive"];
            let rec = &plan["recommendation"];
            assert_eq!(rec["mode"], "team");
            assert_eq!(rec["size"], "large");
            assert_eq!(rec["route"], "bugfix");
            assert!(rec["reasons"].to_string().contains("concurrency"));
            assert_eq!(
                plan["effective"],
                json!({"mode":"solo","size":"small","route":"improvement"})
            );
            assert_eq!(plan["deviations"].as_array().unwrap().len(), 3);
            assert!(
                task.call("status", &[], 0)
                    .contains("Owner requested a local refactor")
            );
            assert!(
                initial["roles"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("reviewer"))
            );
            assert_ne!(initial["stage"], "implement");
            task.call("replan", &["Review scope"], 0);
            assert_eq!(&task.handoff()["recommendation"], rec);
        }

        #[test]
        fn legacy_workflow_records_load_without_a_planner_recommendation() {
            let task = start(&["--max-agents", "1"]);
            let mut legacy = task.state();
            assert_eq!(legacy["adaptive"]["recommendation"]["mode"], "solo");
            assert_eq!(legacy["adaptive"]["deviations"], json!([]));
            for key in ["effective", "recommendation", "deviations"] {
                legacy["adaptive"].as_object_mut().unwrap().remove(key);
            }
            legacy["adaptive"]["inputs"] = json!({"mode":"solo"});
            put(
                &task.root,
                ".work/demo.yaml",
                &serde_saphyr::to_string(&legacy).unwrap(),
            );
            task.call("replan", &["Legacy scope"], 0);
            assert_eq!(task.state()["mode"], "solo");
            assert!(task.handoff().get("recommendation").is_none());
        }
    }
}
