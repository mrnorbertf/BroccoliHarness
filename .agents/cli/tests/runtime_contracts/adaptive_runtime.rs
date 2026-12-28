use crate::support::{command, git, native, observe, put, repo, stdin};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}
impl Fixture {
    fn new(mode: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        command(
            Command::new(native()).current_dir(temp.path()).args([
                "generator",
                "create",
                "project",
            ]),
            0,
        );
        let root = temp.path().join("project");
        fs::create_dir(root.join("node_modules")).unwrap();
        for name in ["yaml", "smol-toml"] {
            symlink(
                repo().join("node_modules").join(name),
                root.join("node_modules").join(name),
            )
            .unwrap();
        }
        git(&root, &["init", "-b", "main"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-m", "Fixture"]);
        let f = Self { _temp: temp, root };
        f.run(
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
        f
    }
    fn run(&self, action: &str, args: &[&str], code: i32) -> String {
        command(
            Command::new(native())
                .current_dir(&self.root)
                .args(["workflow", action, "demo"])
                .args(args),
            code,
        )
    }
    fn state(&self) -> Value {
        serde_saphyr::from_str(&self.read(".work/demo.yaml")).unwrap()
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.root.join(name)).unwrap()
    }
    fn bridge(&self, rows: &[Value], expected: i32) -> String {
        let input = rows
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        stdin(
            Command::new("node").current_dir(&self.root).args([
                ".agents/scripts/adaptive-runtime.mjs",
                "stream",
                "demo",
            ]),
            &input,
            expected,
        )
        .1
    }
    fn recover(&self, pid: u32, code: i32) -> String {
        command(
            Command::new("node").current_dir(&self.root).args([
                ".agents/scripts/adaptive-runtime.mjs",
                "recover",
                "demo",
                &pid.to_string(),
            ]),
            code,
        )
    }
    fn context(&self, key: Option<&str>) -> Value {
        let mut args = vec!["--context"];
        args.extend(key);
        serde_json::from_str(&self.run("handoff", &args, 0)).unwrap()
    }
}

fn extend(value: &Value, fields: Value) -> Value {
    let mut copy = value.clone();
    copy.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    copy
}

#[test]
fn client_stream_resumes_partial_batch_rejects_bare_stop_and_guards_writer_recovery() {
    let f = Fixture::new("auto");
    let handoff: Value = serde_json::from_str(&f.run("handoff", &[], 0)).unwrap();
    let base = json!({"change":"demo","stage":handoff["stage"],"attempt":handoff["attempt"],"revision":handoff["revision"],"agent_id":"/root/inspector"});
    let launch = extend(
        &base,
        json!({"hook_event_name":"SubagentStart","event_id":"a","agent_type":"broccoli_explorer","prompt":"sensitive"}),
    );
    let cancelled = extend(
        &base,
        json!({"type":"SubagentCancelled","event_id":"b","result":"Interrupted"}),
    );
    let complete = extend(
        &base,
        json!({"type":"SubagentCompleted","event_id":"d","launch_id":"c","result":"Checked typo"}),
    );
    let accepted = extend(
        &base,
        json!({"agent_id":"lead","type":"StageSatisfied","event_id":"e","result":"Lead checked correction"}),
    );
    let batch = [
        launch.clone(),
        cancelled,
        extend(&launch, json!({"event_id":"c"})),
        complete.clone(),
        accepted.clone(),
    ];
    let error = f.bridge(
        &[launch, extend(&complete, json!({"type":"SubagentStop"}))],
        1,
    );
    assert!(error.contains("Unsupported"));
    assert_eq!(f.state()["history"].as_array().unwrap().len(), 2);
    assert!(!f.state().to_string().contains("sensitive"));
    let pid = std::process::id();
    put(&f.root, ".work/demo.writer", &pid.to_string());
    assert!(f.recover(pid, 1).contains("still active"));
    let mut child = Command::new("node").args(["-e", ""]).spawn().unwrap();
    let dead = child.id();
    assert!(child.wait().unwrap().success());
    put(&f.root, ".work/demo.writer", &dead.to_string());
    assert!(f.recover(pid, 1).contains("Writer changed"));
    f.recover(dead, 0);
    f.bridge(&batch, 0);
    f.bridge(&batch, 0);
    assert_eq!(f.state()["history"].as_array().unwrap().len(), 6);
    assert_ne!(f.state()["stage"], handoff["stage"]);
    assert!(
        f.bridge(&[extend(&accepted, json!({"event_id":"f"}))], 1)
            .contains("Stale")
    );
    assert!(
        f.bridge(&[extend(&accepted, json!({"change":"other"}))], 1)
            .contains("Wrong task")
    );
}

fn ingest(cwd: &Path, input: &str, metadata: Option<Value>, code: i32) -> (String, String) {
    let mut cmd = Command::new("node");
    cmd.current_dir(cwd).arg(".agents/scripts/usage.mjs");
    if let Some(metadata) = metadata {
        cmd.arg(metadata.to_string());
    }
    stdin(&mut cmd, input, code)
}

#[test]
fn unavailable_usage_and_timing_remain_explicit_without_retaining_transcripts() {
    let f = Fixture::new("solo");
    let raw = r#"{"type":"item.completed","text":"secret"}
{"type":"turn.completed","usage":{"input_tokens":0,"cached_input_tokens":0,"output_tokens":4,"text":"secret"}}"#;
    let (output, _) = ingest(&f.root, raw, None, 0);
    let usage: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(
        usage,
        json!({"inputTokens":0,"cachedInputTokens":0,"outputTokens":4})
    );
    for bad in [
        "secret".to_owned(),
        format!("{raw}\n{raw}"),
        r#"{"type":"turn.failed"}"#.to_owned(),
    ] {
        let (output, error) = ingest(&f.root, &bad, None, 1);
        assert!(!format!("{output}{error}").contains("secret"));
    }
    let handoff: Value = serde_json::from_str(&f.run("handoff", &[], 0)).unwrap();
    let event=json!({"stage":handoff["stage"],"attempt":handoff["attempt"],"revision":handoff["revision"],"id":"partial","action":"block","result":"Blocked","usage":usage}).to_string();
    f.run("event", &[&event], 0);
    f.run("report", &[], 0);
    let report = f.read(".work/reports/demo/report.md");
    assert!(report.contains("unavailable | 0 | 0 | 4 | unavailable | unavailable | unavailable"));
    assert!(!format!("{report}{}", f.read(".work/demo.yaml")).contains("secret"));
}

#[test]
fn usage_accepts_recovered_turns_and_reserves_tokens_for_final_completion() {
    let recovered = r#"{"type":"error","message":"Reconnecting..."}
{"type":"turn.completed"}"#;
    let (output, _) = ingest(repo(), recovered, Some(json!({"waitMs":0})), 0);
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({"waitMs":0})
    );
    let completed = r#"{"type":"turn.completed","usage":{"input_tokens":10}}"#;
    for key in ["inputTokens", "cachedInputTokens", "outputTokens"] {
        ingest(repo(), completed, Some(json!({(key):2})), 1);
    }
    ingest(
        repo(),
        &format!("{{\"type\":\"turn.failed\"}}\n{completed}"),
        None,
        1,
    );
    ingest(repo(), r#"{"type":"error"}"#, None, 1);
    let (output,_)=stdin(Command::new("bash").current_dir(repo()).args(["-o","pipefail","-c",
       r#"if usage=$( (cat; exit 7) | node .agents/scripts/usage.mjs); then echo "$usage"; else exit 1; fi"#]),completed,1);
    assert!(output.is_empty());
}

#[test]
fn reuse_bounded_scoped_context_across_handoffs_and_mode_evaluations() {
    let f = Fixture::new("solo");
    let first = f.context(None);
    assert_eq!(first["context"]["reused"], false);
    assert!(first["context"]["bytes"].as_u64().unwrap() <= 16384);
    assert_eq!(first["context"]["content"]["goal"], first["goal"]);
    f.run("pass", &["Implemented and checked"], 0);
    let key = first["context"]["key"].as_str();
    let next = f.context(key);
    assert_eq!(next["stage"], "verify");
    assert_eq!(next["context"]["reused"], true);
    assert!(next["context"].get("content").is_none());
    assert_eq!(next["last"], "Implemented and checked");
    assert!(f.run("handoff", &["--context", "bad"], 1).contains("KEY"));
    put(
        &f.root,
        "AGENTS.md",
        &format!("{}\nUpdated guidance\n", f.read("AGENTS.md")),
    );
    let changed = f.context(key);
    assert_eq!(changed["context"]["reused"], false);
    assert_ne!(changed["context"]["key"], first["context"]["key"]);
    assert_eq!(changed["stale"], true);
    let data = observe(
        &f.root,
        r#"
        import { readFileSync } from 'node:fs';
        import { taskContext } from './.agents/scripts/task-context.mjs';
        import { trialContext } from './scripts/mode-evals.mjs';
        const revision=JSON.parse(readFileSync(0,'utf8'));
        const prefix=trialContext(process.env.BROCCOLI_FIXTURE_ROOT,{files:['AGENTS.md'],scope:'web'},'Task');
        const cold={}, warm={};
        const a=prefix(cold,revision), b=prefix(warm,revision);
        console.log(JSON.stringify({a,b,cold,warm,large:taskContext('id','€'.repeat(6000))}));
    "#,
        changed["revision"].clone(),
    );
    assert_eq!(data["a"], data["b"]);
    assert_eq!(data["cold"]["context"]["reused"], false);
    assert_eq!(data["warm"]["context"]["reused"], true);
    assert!(!data["warm"].to_string().contains("Updated guidance"));
    assert_eq!(data["large"]["omitted"], true);
}

#[test]
fn refresh_changed_evidence_and_preserve_independent_verdicts() {
    let f = Fixture::new("solo");
    let mut task = f.state();
    task["stage"] = json!("verify");
    task["scope"] = json!(["web"]);
    let fingerprint = format!("{:x}", Sha256::digest(b"example"));
    task["adaptive"]["inputs"]["files"] = json!(["docs/sample.md"]);
    put(&f.root, "docs/sample.md", "example");
    put(
        &f.root,
        "docs/operations.md",
        &format!(
            "- Reviewed lesson · web · Check the current layout · docs/sample.md#L1 · {}\n",
            &fingerprint[..16]
        ),
    );
    task["history"].as_array_mut().unwrap().push(
        json!({"stage":"verify","action":"finish","role":"qa","agent":"qa","result":"APPROVED"}),
    );
    let read = |task: &Value, key: Value| {
        observe(
            &f.root,
            r#"
        import { readFileSync } from 'node:fs';
        import { handoff } from './.agents/scripts/adaptive-runtime.mjs';
        const {task,key}=JSON.parse(readFileSync(0,'utf8'));
        console.log(JSON.stringify(handoff(task,'candidate',process.env.BROCCOLI_FIXTURE_ROOT,key?['--context',key]:['--context'])));
    "#,
            json!({"task":task,"key":key}),
        )
    };
    let initial = read(&task, Value::Null);
    assert!(!initial.to_string().contains("APPROVED"));
    assert_eq!(
        initial["context"]["content"]["lessons"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let key = &initial["context"]["key"];
    task["scope"] = json!(["backend"]);
    let backend = read(&task, key.clone());
    assert_eq!(backend["context"]["reused"], false);
    assert_eq!(backend["context"]["content"]["lessons"], json!([]));
    task["scope"] = json!(["web"]);
    put(&f.root, "docs/sample.md", "new example");
    let changed = read(&task, key.clone());
    assert_eq!(changed["context"]["reused"], false);
    assert_eq!(changed["context"]["content"]["lessons"], json!([]));
    task["history"]
        .as_array_mut()
        .unwrap()
        .push(json!({"stage":"verify","action":"block","result":"Missing evidence"}));
    assert_eq!(read(&task, Value::Null)["last"], "Missing evidence");
    put(&f.root, "example.js", "before");
    let observed = observe(
        &f.root,
        r#"
        import { writeFileSync } from 'node:fs';
        import { join } from 'node:path';
        import { trialContext, verdict } from './scripts/mode-evals.mjs';
        const root=process.env.BROCCOLI_FIXTURE_ROOT;
        const prefix=trialContext(root,{files:['example.js'],scope:'web'},'Task');
        const before=prefix({},'first');
        writeFileSync(join(root,'example.js'),'after');
        const record={};
        const after=prefix(record,'second');
        console.log(JSON.stringify({before,after,record,blocked:verdict('verify','BLOCKED'),other:verdict('verify','No decision')}));
    "#,
        Value::Null,
    );
    assert!(observed["before"].as_str().unwrap().contains("before"));
    assert!(observed["after"].as_str().unwrap().contains("after"));
    assert_eq!(observed["record"]["context"]["reused"], false);
    assert_eq!(observed["blocked"], "declined");
    assert_eq!(observed["other"], "format");
}
