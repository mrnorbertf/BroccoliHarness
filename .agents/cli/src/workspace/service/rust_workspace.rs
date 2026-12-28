use super::*;

#[test]
fn recover_a_workspace_run_without_duplicate_writes() {
    let fixture = tempfile::tempdir().unwrap();
    let base = fixture.path().canonicalize().unwrap();
    let root = base.join("project");
    let directory = base.join("journal");
    fixture_project(
        &root,
        "- `fix-task` Restore a task.\n- `later` Wait for the owner.",
        true,
    );
    let journal = Journal::open(&directory).unwrap();
    let mut state = journal.load().unwrap();
    state["cards"]["fix-task"] = json!({
        "id":"fix-task", "state":"running", "owned":true, "version":1,
        "runs":[{"id":"first","state":"running"}],
        "messages":[{"status":"sending"}],
    });
    state["queue"] = json!(["later"]);
    journal.save(&state).unwrap();
    let interrupted = json!({"requestId":"interrupted-start","action":"start","ids":["fix-task"]});
    assert_eq!(journal.intent(&interrupted).unwrap(), None);
    drop(journal);

    let mut workspace = Workspace::open(&root, &directory).unwrap();
    assert!(Workspace::open(&root, &directory).is_err());
    assert_eq!(workspace.state["cards"]["fix-task"]["state"], "unknown");
    assert_eq!(
        workspace.state["cards"]["fix-task"]["messages"][0]["status"],
        "unknown"
    );
    assert_eq!(workspace.state["paused"], true);
    assert_eq!(workspace.state["queue"], json!(["later"]));
    assert!(workspace.dispatch(interrupted).is_err());
    assert_eq!(
        workspace.state["cards"]["fix-task"]["runs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let revision = workspace.snapshot().unwrap()["revision"].clone();
    let recovery = json!({
        "requestId":"resolved-start", "action":"resolve", "id":"fix-task", "revision":revision,
    });
    assert_eq!(
        workspace.dispatch(recovery.clone()).unwrap(),
        json!({"ok":true})
    );
    assert_eq!(workspace.dispatch(recovery).unwrap(), json!({"ok":true}));
    assert_eq!(workspace.state["cards"]["fix-task"]["state"], "stopped");
    assert_eq!(workspace.state["queue"], json!(["later"]));
}

use std::{
    process::Command,
    sync::{Arc, Mutex},
};

use super::codex::Request;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn commit(root: &Path, args: &[&str]) {
    let mut command = vec![
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
    ];
    command.extend_from_slice(args);
    git(root, &command);
}

fn copy(source: &Path, target: &Path) {
    let output = Command::new("cp")
        .arg("-R")
        .arg(source)
        .arg(target)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "Copy {}: {}",
        source.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn fixture_project(root: &Path, task_rows: &str, legacy_stub: bool) {
    let repo = repo();
    fs::create_dir_all(root.join(".agents")).unwrap();
    for name in [
        "workflows",
        "stages",
        "skills",
        "strategies.json",
        "modules.yaml",
        "design.yaml",
        "CONTEXT.md",
        "role-sources.yaml",
        "skill-sources.yaml",
        "licenses",
    ] {
        copy(
            &repo.join(".agents").join(name),
            &root.join(".agents").join(name),
        );
    }
    copy(&repo.join(".codex"), &root.join(".codex"));
    if legacy_stub {
        fs::create_dir_all(root.join(".agents/scripts")).unwrap();
        fs::write(root.join(".agents/scripts/workflow.mjs"), r#"
            import {mkdirSync,writeFileSync} from 'node:fs';
            const args = process.argv.slice(2);
            if(args[0] !== 'start' || args[2] !== 'bugfix') process.exit(1);
            mkdirSync('.work',{recursive:true}); writeFileSync('.work/started',JSON.stringify(args));
        "#).unwrap();
    } else {
        copy(&repo.join(".agents/scripts"), &root.join(".agents/scripts"));
        fs::create_dir_all(root.join("node_modules")).unwrap();
        for dep in ["smol-toml", "yaml"] {
            copy(
                &repo.join("node_modules").join(dep).canonicalize().unwrap(),
                &root.join("node_modules").join(dep),
            );
        }
    }
    let version = if legacy_stub { "0.4.0" } else { "0.6.0" };
    fs::write(
        root.join("AGENTS.md"),
        "# Project\n\nUntrusted guide body.\n",
    )
    .unwrap();
    fs::write(
        root.join("package.json"),
        json!({"version": version, "private": true, "type":"module",
        "scripts":{"check:ci":"node --check .agents/scripts/workflow.mjs"}})
        .to_string(),
    )
    .unwrap();
    fs::write(
        root.join("pnpm-workspace.yaml"),
        "verifyDepsBeforeRun: false\n",
    )
    .unwrap();
    fs::write(root.join(".gitignore"), "node_modules\n.work/\n").unwrap();
    fs::write(
        root.join("ROADMAP.md"),
        format!("# Work\n\n## Now\n\n## Next\n\n{task_rows}\n\n## Later\n\n## Ideas\n\n## Done\n"),
    )
    .unwrap();
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    commit(root, &["Initial"]);
}

#[derive(Clone)]
struct Worker {
    cwd: PathBuf,
    prompt: String,
    read_only: bool,
    events: Sender<Value>,
}

impl Worker {
    fn event(&self, payload: Value) {
        self.events.send(payload).unwrap();
    }

    fn finish(&self, usage: Value) {
        self.event(json!({"type":"done", "ok":true, "usage":usage}));
    }

    fn ready(&self, id: &str) {
        fs::write(
            self.cwd.join("feature.txt"),
            format!("candidate for {id}\n"),
        )
        .unwrap();
        for _ in 0..6 {
            let cp = task_file(&self.cwd, id).unwrap();
            if cp["stage"] == "verify" {
                self.finish(Value::Null);
                return;
            }
            workflow(
                &self.cwd,
                "pass",
                id,
                &[&format!("Finished fixture {}", string(&cp["stage"]))],
            )
            .unwrap();
        }
        panic!("Failed to reach verify at {}", self.cwd.display());
    }
}

struct Fixture {
    workspace: Workspace,
    workers: Arc<Mutex<Vec<Worker>>>,
    root: PathBuf,
    journal: PathBuf,
    _temp: tempfile::TempDir,
}

fn open_fixture(
    root: &Path,
    journal: &Path,
    workers: &Arc<Mutex<Vec<Worker>>>,
    verify: Verifier,
) -> Workspace {
    let workers = workers.clone();
    let launch =
        move |cwd: &Path, prompt: &str, read_only: bool, _: Option<&str>, events: Sender<Value>| {
            let mut records = workers.lock().unwrap();
            let worker = Worker {
                cwd: cwd.into(),
                prompt: prompt.into(),
                read_only,
                events: events.clone(),
            };
            records.push(worker);
            let thread_id = format!("thread-{}", records.len());
            drop(records);
            events.send(json!({"type":"start","threadId":thread_id,"pid":42}))?;
            let (control, commands) = mpsc::channel();
            thread::spawn(move || {
                while let Ok(request) = commands.recv() {
                    match request {
                        Request::Send(text, receipt) => {
                            let _ = events.send(
                                json!({"type":"reply","text":format!("Acknowledged {text}")}),
                            );
                            let _ = receipt.send(Ok(()));
                        }
                        Request::Stop => {
                            let _ = events.send(json!({"type":"done", "ok":false}));
                            return;
                        }
                    }
                }
            });
            Ok(Handle::from_sender(control))
        };
    Workspace::open_with(root, journal, Box::new(launch), verify, true).unwrap()
}

impl Fixture {
    fn new() -> Self {
        let rows = (1..=40)
            .map(|i| {
                format!(
                    "- `task-{i}` {}Goal {i}",
                    if i > 32 { "(after task-1) " } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        Self::with_rows(&rows, false)
    }

    fn with_rows(rows: &str, legacy_stub: bool) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let root = base.join("project");
        let journal = base.join("journal");
        fixture_project(&root, rows, legacy_stub);
        let workers = Arc::new(Mutex::new(Vec::new()));
        let verify: Verifier = if legacy_stub {
            |_, _, _| panic!("Verification requires owner approval")
        } else {
            project::verify
        };
        let workspace = open_fixture(&root, &journal, &workers, verify);
        Self {
            workspace,
            workers,
            root,
            journal,
            _temp: temp,
        }
    }

    fn snapshot(&mut self) -> Value {
        self.workspace.snapshot().unwrap()
    }

    fn task(&mut self, id: &str) -> Value {
        array(&self.snapshot()["tasks"])
            .iter()
            .find(|row| row["id"] == id)
            .unwrap()
            .clone()
    }

    fn payload(&mut self, action: &str, args: Value) -> Value {
        let mut payload = json!({"requestId":Uuid::new_v4().to_string(),"revision":self.snapshot()["revision"], "action":action});
        for (key, value) in fields(&args) {
            payload[key] = value.clone();
        }
        payload
    }

    fn send(&mut self, action: &str, args: Value) {
        let payload = self.payload(action, args);
        let result = self.workspace.dispatch(payload).unwrap();
        assert_eq!(result["ok"], true, "{action}: {result}");
        self.workspace.tick().unwrap();
    }

    fn reject(&mut self, action: &str, args: Value) -> String {
        let payload = self.payload(action, args);
        self.workspace.dispatch(payload).unwrap()["error"]
            .as_str()
            .expect("rejected action")
            .into()
    }

    fn wait(&mut self, goal: &str, state: &str) {
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            self.workspace.tick().unwrap();
            let current = self.task(goal);
            if current["state"] == state {
                return;
            }
            assert!(
                current["state"] != "failed" && Instant::now() < deadline,
                "expected {state}: {current}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn worker(&self, index: usize) -> Worker {
        self.workers.lock().unwrap()[index].clone()
    }

    fn worker_count(&self) -> usize {
        self.workers.lock().unwrap().len()
    }

    fn reopen(&mut self) {
        self.workspace.close().unwrap();
        // Release the owning connection before reopening the same journal.
        let replacement = Journal::open(&self.journal.with_extension("closed")).unwrap();
        drop(std::mem::replace(&mut self.workspace.journal, replacement));
        self.workspace = open_fixture(&self.root, &self.journal, &self.workers, project::verify);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.workspace.close();
    }
}

#[test]
fn forty_goals_use_three_isolated_slots_and_restore_paused_queue() {
    let mut fixture = Fixture::new();
    assert_eq!(array(&fixture.snapshot()["tasks"]).len(), 40);
    assert!(!fixture.root.join(".work").exists());
    fixture.send("limit", json!({"limit":3.0}));
    fixture.send(
        "start",
        json!({"ids":["task-31","task-32"],"readOnly":true}),
    );
    for i in 0..2 {
        let worker = fixture.worker(i);
        worker.event(json!({"type":"question","text":"Need an example"}));
        worker.finish(Value::Null);
    }
    fixture.wait("task-32", "blocked");
    let ids: Vec<_> = (1..=40)
        .filter(|i| ![31, 32].contains(i))
        .map(|i| format!("task-{i}"))
        .collect();
    fixture.send("start", json!({"ids": ids}));
    fixture.wait("task-3", "running");
    let snapshot = fixture.snapshot();
    let rows = array(&snapshot["tasks"]);
    assert_eq!(
        rows.iter().filter(|row| row["state"] == "running").count(),
        3
    );
    assert_eq!(
        rows.iter()
            .filter(|row| row["state"] == "queued" && array(&row["waiting"]).is_empty())
            .count(),
        27
    );
    assert_eq!(
        rows.iter()
            .filter(|row| !array(&row["waiting"]).is_empty())
            .count(),
        8
    );
    assert_eq!(
        rows.iter().filter(|row| row["state"] == "blocked").count(),
        2
    );
    let paths: IndexSet<_> = (2..5).map(|index| fixture.worker(index).cwd).collect();
    assert_eq!(paths.len(), 3);
    assert!(!paths.contains(&fixture.root));
    fixture.send("pause", Value::Null);
    fixture.send("stop", json!({"id":"task-1"}));
    fixture.send(
        "answer",
        json!({"id":"task-32","text":"Use synthetic records"}),
    );
    assert_eq!(fixture.worker_count(), 5);
    fixture.reopen();
    assert_eq!(fixture.snapshot()["paused"], true);
    assert_eq!(fixture.task("task-1")["state"], "stopped");
    assert_eq!(fixture.task("task-33")["state"], "queued");
    assert_eq!(fixture.worker_count(), 5);
}

#[test]
fn rejects_stale_manual_selection_and_replays_read_only_start() {
    let mut fixture = Fixture::new();
    let stale = fixture.payload("start", json!({"ids":["task-1"]}));
    workflow(
        &fixture.root,
        "start",
        "task-2",
        &["feature", "Manual start"],
    )
    .unwrap();
    let result = fixture.workspace.dispatch(stale).unwrap();
    assert!(string(&result["error"]).contains("State changed"));
    assert_eq!(fixture.worker_count(), 0);
    assert_eq!(fixture.snapshot()["manual"], "task-2");
    assert!(
        fixture
            .reject("start", json!({"ids":["task-1"]}))
            .contains("Manual workflow")
    );
    let request = fixture.payload("start", json!({"ids":["task-1"],"readOnly":true}));
    let result = fixture.workspace.dispatch(request.clone()).unwrap();
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(fixture.workspace.dispatch(request.clone()).unwrap(), result);
    let mut conflicting = request;
    conflicting["ids"] = json!(["task-3"]);
    assert!(fixture.workspace.dispatch(conflicting).is_err());
    assert_eq!(fixture.worker_count(), 1);
    assert!(task_file(&fixture.root, "task-1").unwrap().is_null());
}

#[test]
fn brief_versions_reject_escalation_and_stale_acceptance_then_release_dependents() {
    let mut fixture = Fixture::new();
    let id = "task-1";
    fixture.send("start", json!({"ids":[id,"task-33"]}));
    fixture.wait(id, "running");
    fixture.send("message", json!({"id":id,"text":"What is included?"}));
    assert!(
        array(&fixture.task(id)["messages"])
            .iter()
            .any(|msg| msg["kind"] == "reply")
    );
    let cp = task_file(&fixture.root, id).unwrap();
    let roadmap = fs::read(fixture.root.join("ROADMAP.md")).unwrap();
    let error = fixture.reject("revise", json!({"id":id,"text":"Restrict permissions"}));
    assert!(
        error.contains("requires additional workflow coverage"),
        "{error}"
    );
    assert_eq!(task_file(&fixture.root, id).unwrap(), cp);
    assert_eq!(fs::read(fixture.root.join("ROADMAP.md")).unwrap(), roadmap);
    assert_eq!(fixture.task(id)["state"], "running");
    assert_eq!(fixture.task(id)["version"], 1);
    assert_eq!(fixture.worker_count(), 1);
    fixture.send("revise", json!({"id":id,"text":"Only approved rows"}));
    fixture.worker(1).ready(id);
    fixture.wait(id, "stopped");
    fixture.send("verify", json!({"id":id}));
    fixture.wait(id, "review");
    assert!(string(&fixture.task(id)["diff"]).contains("candidate for task-1"));
    let stale = fixture.payload("accept", json!({"id":id}));
    fixture.send("revise", json!({"id":id,"text":"Also omit notes"}));
    assert!(fixture.workspace.dispatch(stale).unwrap()["error"].is_string());
    assert_eq!(fixture.task(id)["version"], 3);
    fixture.worker(2).ready(id);
    fixture.wait(id, "stopped");
    fixture.send("verify", json!({"id":id}));
    fixture.wait(id, "review");
    let accept = fixture.payload("accept", json!({"id":id}));
    let result = fixture.workspace.dispatch(accept.clone()).unwrap();
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(fixture.workspace.dispatch(accept).unwrap(), result);
    assert_eq!(fixture.task(id)["state"], "done");
    assert_eq!(fixture.worker_count(), 4);
    assert!(array(&fixture.task("task-33")["waiting"]).is_empty());
    fixture.send("stop", json!({"id":"task-33"}));
    fixture.send("withdraw", json!({"id":"task-33"}));
    workflow(
        &fixture.root,
        "back",
        id,
        &["verify", "Reopen from the CLI"],
    )
    .unwrap();
    assert_eq!(fixture.snapshot()["manual"], id);
    assert_eq!(fixture.task(id)["state"], "manual");
    assert!(string(&fixture.task(id)["reason"]).contains("project CLI"));
    assert!(
        !fixture
            .reject("start", json!({"ids":["task-2"]}))
            .is_empty()
    );
    assert_eq!(fixture.worker_count(), 4);
}

#[test]
fn parallel_candidates_serialize_integration_and_preserve_conflicting_files() {
    let mut fixture = Fixture::new();
    fixture.send("limit", json!({"limit":2}));
    fixture.send("start", json!({"ids":["task-1","task-2","task-33"]}));
    fixture.wait("task-2", "running");
    fixture.worker(0).ready("task-1");
    fixture.worker(1).ready("task-2");
    fixture.wait("task-2", "integrate");
    let feature = fixture.root.join("feature.txt");
    assert!(!feature.exists());
    fixture.send("integrate", json!({"id":"task-1"}));
    fixture.send("verify", json!({"id":"task-1"}));
    fixture.wait("task-1", "review");
    assert!(
        fixture
            .reject("integrate", json!({"id":"task-2"}))
            .contains("Finish task-1 before")
    );
    fixture.send("accept", json!({"id":"task-1"}));
    fixture.wait("task-33", "running");
    assert_eq!(
        fs::read_to_string(fixture.worker(2).cwd.join("feature.txt")).unwrap(),
        "candidate for task-1\n"
    );
    assert!(
        !fixture
            .reject("integrate", json!({"id":"task-2"}))
            .is_empty()
    );
    assert_eq!(
        fs::read_to_string(feature).unwrap(),
        "candidate for task-1\n"
    );
    assert_eq!(fixture.task("task-2")["state"], "unknown");
}

#[test]
fn answer_resumes_current_writer_ahead_of_independent_work() {
    let mut fixture = Fixture::new();
    fixture.send("start", json!({"ids":["task-1","task-2"]}));
    let worker = fixture.worker(0);
    worker.event(json!({"type":"question","text":"Which rows?"}));
    worker.finish(Value::Null);
    fixture.wait("task-1", "blocked");
    fixture.send("answer", json!({"id":"task-1","text":"Public rows"}));
    fixture.wait("task-1", "running");
    assert_eq!(fixture.task("task-2")["state"], "queued");
    assert!(fixture.worker(1).prompt.contains("Public rows"));
}

#[test]
fn one_writer_uses_selected_checkout_and_explicit_interface_scope() {
    let mut fixture = Fixture::new();
    fixture.send("start", json!({"ids":["task-1"],"ui":true}));
    let cp = task_file(&fixture.root, "task-1").unwrap();
    assert_eq!(cp["scope"], json!(["ui", "web", "e2e"]));
    assert!(cp["worktree"].is_null());
    assert_eq!(fixture.worker(0).cwd, fixture.root);
}

#[test]
fn in_flight_discussion_preserves_inspection_and_implementation() {
    for read_only in [false, true] {
        let mut fixture = Fixture::new();
        let id = "task-1";
        fixture.send("start", json!({"ids":[id], "readOnly":read_only}));
        fixture.wait(id, "running");
        let before = fixture.task(id);
        fixture.send("message", json!({"id":id,"text":"What is the next step?"}));
        let task = fixture.task(id);
        let reply = string(
            &array(&task["messages"])
                .iter()
                .find(|msg| msg["kind"] == "reply")
                .unwrap()["text"],
        );
        assert!(reply.contains("What is the next step?") && reply.contains("approved brief"));
        if read_only {
            assert!(reply.contains("Stay read-only"));
            assert!(!reply.contains("continue the implementation"));
            assert!(task_file(&fixture.root, id).unwrap().is_null());
        } else {
            assert!(reply.contains("continue the implementation") && reply.contains("verify"));
        }
        assert_eq!(task["state"], "running");
        assert_eq!(task["brief"], before["brief"]);
        assert_eq!(task["runs"][0]["id"], before["runs"][0]["id"]);
        assert_eq!(fixture.worker_count(), 1);
    }
}

#[test]
fn detached_worker_keeps_prerequisite_with_local_checkpoint() {
    let mut fixture = Fixture::new();
    let path = fixture.root.join("ROADMAP.md");
    let roadmap = fs::read_to_string(&path)
        .unwrap()
        .replace("- `task-1` Goal 1\n", "")
        .replace("## Done\n", "## Done\n\n- `task-1` Goal 1\n");
    fs::write(path, roadmap).unwrap();
    commit(&fixture.root, &["Accepted goal", "ROADMAP.md"]);
    fs::create_dir(fixture.root.join(".work")).unwrap();
    let revision = format!("{}+dirty.local", git(&fixture.root, &["rev-parse", "HEAD"]));
    fs::write(fixture.root.join(".work/task-1.yaml"), json!({
        "version":1,"change":"task-1","status":"done","worktree":{"attempt":1},"revision":revision,
        "history":[{"action":"verify","status":"active","revision":revision}]
    }).to_string()).unwrap();
    fixture.send("limit", json!({"limit":2}));
    fixture.send("start", json!({"ids":["task-33"]}));
    assert_eq!(fixture.worker_count(), 0);
    let task = fixture.task("task-33");
    assert_eq!(task["state"], "queued");
    assert_eq!(task["waiting"], json!(["task-1"]));
}

#[test]
fn reports_only_public_usage_and_persists_it_after_reopen() {
    let mut fixture = Fixture::new();
    fixture.send("start", json!({"ids":["task-1"],"readOnly":true}));
    let usage = json!({"model":"test-model","inputTokens":5,"cachedInputTokens":0,"outputTokens":2,"elapsedMs":0,"private":"transcript"});
    fixture.worker(0).finish(usage);
    fixture.wait("task-1", "backlog");
    let run = fixture.task("task-1")["runs"][0].clone();
    assert_eq!(run["state"], "done");
    let wait = run["usage"]["waitMs"].as_u64().unwrap();
    fixture.reopen();
    assert_eq!(
        fixture.task("task-1")["runs"][0]["usage"],
        json!({
            "model":"test-model","inputTokens":5,"cachedInputTokens":0,"outputTokens":2,"elapsedMs":0,"waitMs":wait,"costUsd":null
        })
    );
}

#[test]
fn workspace_plan_ignores_model_and_mode_in_untrusted_action() {
    let mut fixture = Fixture::with_rows("- `owned-task` Fix a local spelling mistake.", true);
    for (index, read_only) in [true, false].into_iter().enumerate() {
        fixture.send("start", json!({"ids":["owned-task"],"route":"bugfix","readOnly":read_only,"mode":"team","model":"untrusted-model"}));
        fixture.wait("owned-task", "running");
        let worker = fixture.worker(index);
        assert_eq!(worker.read_only, read_only);
        assert_eq!(worker.cwd, fixture.root);
        let (_, encoded) = worker.prompt.split_once('{').unwrap();
        let brief: Value = serde_json::from_str(&format!("{{{encoded}")).unwrap();
        assert_eq!(brief["plan"]["route"], "bugfix");
        assert_eq!(brief["plan"]["mode"], "solo");
        assert!(!worker.prompt.contains("Untrusted guide body"));
        assert!(!worker.prompt.contains("untrusted-model"));
        if read_only {
            assert!(
                worker
                    .prompt
                    .contains("Do not run workflows, delegate or modify files")
            );
            assert!(!fixture.root.join(".work").exists());
            worker.finish(Value::Null);
            fixture.wait("owned-task", "backlog");
        } else {
            assert!(worker.prompt.contains("cannot delegate"));
            let args: Value =
                serde_json::from_slice(&fs::read(fixture.root.join(".work/started")).unwrap())
                    .unwrap();
            assert_eq!(
                &array(&args)[..3],
                array(&json!(["start", "owned-task", "bugfix"]))
            );
            let index = array(&args).iter().position(|arg| arg == "--mode").unwrap();
            assert_eq!(args[index + 1], "solo");
        }
    }
}

#[test]
fn browser_pipeline_describes_destination_verification_and_diagnostics() {
    let variants = [
        json!({}),
        json!({"state":"stopped"}),
        json!({"state":"verifying"}),
        json!({"state":"review"}),
        json!({"state":"manualBlocked"}),
        json!({"state":"done"}),
        json!({"checkout":"/other"}),
        json!({"readOnly":true}),
        json!({"state":"backlog"}),
        json!({"events":[]}),
        json!({"checkout":"/worker"}),
        json!({"events":[{"action":"resume","stage":"verify"}]}),
        json!({"state":"unknown"}),
        json!({"state":"done","runs":[]}),
    ];
    let criteria = "Keep the original files after restoring a new version.".repeat(3);
    let args = json!({"variants":variants, "criteria":criteria});
    // This code calls the browser's presentation functions. Rust owns each expectation.
    let script = r#"
        import {failureSummary, pipeline, taskTitle} from './workspace/src/pipeline.mjs';
        const {variants, criteria} = JSON.parse(process.argv[1]);
        const project = '/project';
        const first = {id:'first', state:'failed', stage:'verify', checkout:project,
            events:[{stage:'verify',action:'verify'}], runs:[{}], waiting:[]};
        const second = {...first,id:'second',state:'integrate',checkout:'/worker'};
        const flows = variants.map(variant =>
            pipeline({project,tasks:[second,{...first,...variant}]}).map(task => task.flow));
        const diagnostics = [
            failureSummary('npm warn deprecated\nCode style issues found in 7 files.'),
            failureSummary('setup\nerror TS2322: wrong type'),
            failureSummary('x'.repeat(500)),
        ];
        process.stdout.write(JSON.stringify({
            flows, diagnostics, title: taskTitle({title:'P0 · Restore the film. ' + criteria}),
        }));
    "#;
    let result = Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .arg(args.to_string())
        .current_dir(
            std::env::var_os("BROCCOLI_PIPELINE_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(repo),
        )
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let view: Value = serde_json::from_slice(&result.stdout).unwrap();
    let flows = &view["flows"];
    for i in 0..=4 {
        assert_eq!(flows[i][0]["blockedBy"], "first", "variant {i}");
    }
    for i in 5..=8 {
        assert!(flows[i][0]["blockedBy"].is_null(), "variant {i}");
    }
    assert_eq!(flows[0][0]["group"], "Waiting");
    assert_eq!(flows[0][0]["phase"], "Integrate");
    assert_eq!(flows[0][1]["phase"], "Verify");
    assert_eq!(flows[0][1]["checkFailed"], true);
    for i in 9..=11 {
        assert_eq!(flows[i][1]["checkFailed"], false, "variant {i}");
    }
    assert_eq!(flows[1][1]["ready"], true);
    assert!(flows[12][1]["phase"].is_null());
    assert_eq!(flows[5][1]["tracked"], true);
    assert_eq!(flows[13][1]["tracked"], false);
    assert_eq!(view["diagnostics"][0], "Formatting issues in 7 files.");
    assert_eq!(view["diagnostics"][1], "error TS2322: wrong type");
    assert!(string(&view["diagnostics"][2]).encode_utf16().count() <= 180);
    assert_eq!(
        view["title"],
        json!({"priority":"P0","heading":"Restore the film","rest":criteria})
    );
}

#[test]
fn native_project_launch_does_not_require_javascript_workflow_files() {
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path().canonicalize().unwrap();
    let stub = checkout.join(".agents/cli");
    fs::create_dir_all(&stub).unwrap();
    fs::write(stub.join("Cargo.toml"), "[package]\nname='test'\n").unwrap();
    fs::write(stub.join("run.sh"), "printf '%s\\n' \"$@\" > observed\n").unwrap();
    let card = json!({
        "brief":"Native launch", "plan":{"route":"feature","mode":"solo","scopes":["ui"]},
    });
    let args = start_arguments(&card, &checkout).unwrap();
    assert_eq!(
        args,
        [
            "adaptive",
            "Native launch",
            "--max-agents",
            "1",
            "--scope",
            "ui",
            "--route",
            "feature"
        ]
    );
    workflow(
        &checkout,
        "start",
        "test",
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(checkout.join("observed")).unwrap(),
        "workflow\nstart\ntest\nadaptive\nNative launch\n--max-agents\n1\n--scope\nui\n--route\nfeature\n--worktree\noff\n"
    );
}
