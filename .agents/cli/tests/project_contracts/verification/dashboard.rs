use super::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::fs::symlink,
    process::{Child, Stdio},
    time::Duration,
};

struct Dashboard {
    server: Child,
    port: u16,
}

impl Dashboard {
    fn start(root: &Path) -> Self {
        let mut server = Command::new("node")
            .args(["--input-type=module","-e",r#"
                import {dashboard} from './.agents/scripts/dashboard.mjs';
                process.chdir(process.argv[1]);
                const server=dashboard().listen(0,'127.0.0.1',()=>console.log(server.address().port));
            "#])
            .arg(root).current_dir(repo()).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(server.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        match line.trim().parse() {
            Ok(port) => Self { server, port },
            Err(error) => {
                let _ = server.kill();
                let _ = server.wait();
                panic!("Dashboard failed to announce port: {error}");
            }
        }
    }

    fn request(&self, method: &str, path: &str, header: &str) -> (u16, Vec<u8>) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n{header}\r\n",
            self.port
        )
        .unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        let separator = bytes
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap();
        let headers = std::str::from_utf8(&bytes[..separator]).unwrap();
        let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        let mut body = &bytes[separator + 4..];
        if !headers
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
        {
            return (status, body.to_vec());
        }
        let mut out = Vec::new();
        loop {
            let delimiter = body.windows(2).position(|bytes| bytes == b"\r\n").unwrap();
            let length =
                usize::from_str_radix(std::str::from_utf8(&body[..delimiter]).unwrap(), 16)
                    .unwrap();
            if length == 0 {
                break;
            }
            body = &body[delimiter + 2..];
            out.extend_from_slice(&body[..length]);
            assert_eq!(&body[length..length + 2], b"\r\n");
            body = &body[length + 2..];
        }
        (status, out)
    }

    fn board(&self) -> V {
        let (status, body) = self.request("GET", "/api/tasks", "");
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        serde_json::from_slice(&body).unwrap()
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

fn list(value: &V) -> &[V] {
    value.as_array().unwrap()
}

fn contains(text: &V, fragment: &str) {
    assert!(
        text.as_str().unwrap_or_default().contains(fragment),
        "{text} lacks {fragment}"
    );
}

#[test]
fn project_hooks_and_local_dashboard_isolate_tasks_and_private_payloads() {
    let (_temp, root) = project();
    symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    let config = json_file(&root, ".codex/hooks.json");
    let run = |args: &[&str]| {
        checked(
            Command::new(binary())
                .arg("workflow")
                .args(args)
                .current_dir(&root)
                .env("CODEX_THREAD_ID", "private-session"),
            0,
        )
    };
    let emit = |event: &str, extra: V| {
        let command = config["hooks"][event][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        let script = command.split_whitespace().nth(1).unwrap();
        let mut input = json!({
            "session_id":"private-session","agent_id":"worker","agent_type":"broccoli_analyst",
            "hook_event_name":event,"tool_name":"Bash","tool_input":"private-input",
            "tool_response":"private-result","last_assistant_message":"private-message",
        });
        if let Some(extra) = extra.as_object() {
            input.as_object_mut().unwrap().extend(extra.clone());
        }
        let mut child = Command::new("node")
            .arg(script)
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stdout.trim_ascii(), b"{}");
    };
    let dashboard = Dashboard::start(&root);
    assert_eq!(dashboard.board(), json!({"tasks":[],"errors":[]}));
    assert_eq!(dashboard.request("GET", "/.work/demo.yaml", "").0, 404);
    assert_eq!(dashboard.request("POST", "/api/tasks", "").0, 405);
    assert_eq!(
        dashboard
            .request("GET", "/api/tasks", "Origin: https://example.org\r\n")
            .0,
        403
    );

    run(&["start", "demo", "feature", "goal"]);
    emit("SubagentStart", json!({"session_id":"another"}));
    assert!(!root.join(".work/demo.events").exists());
    emit("SubagentStart", json!({"model":"gpt-6-luna"}));
    run(&["work", "demo", "worker", "analyst", "check A"]);
    emit("PreToolUse", V::Null);
    let task = dashboard.board()["tasks"][0].clone();
    assert_eq!(list(&task["crew"]).len(), 1);
    let agent = &task["crew"][0];
    assert_eq!(agent["confirmed"], true);
    assert_eq!(agent["models"], json!(["gpt-6-luna"]));
    assert_eq!(agent["chat"], 1);
    emit("PreToolUse", json!({"model":"private name with spaces"}));
    assert_eq!(agent["result"], "check A");
    contains(&agent["tool"], "Terminal");
    emit("PostToolUse", V::Null);
    emit("SubagentStop", V::Null);
    let task = dashboard.board()["tasks"][0].clone();
    assert_eq!(task["crew"][0]["action"], "stop");
    let private = format!("{task}{}", read(&root, ".work/demo.events"));
    assert!(!private.contains("private-") && !private.contains("revision"));
    run(&["finish", "demo", "worker", "scenarios"]);

    let paths = ["/root/map", "/root/sub/map", "map"];
    for agent in paths {
        run(&["work", "demo", agent, "explorer", "trace"]);
        emit("PreToolUse", json!({"agent_id":agent}));
    }
    emit("PreToolUse", json!({"agent_id":"/root/../map"}));
    let current = dashboard.board();
    let crew = list(&current["tasks"][0]["crew"]);
    assert_eq!(crew.len(), 4);
    for agent in paths {
        contains(
            &crew.iter().find(|entry| entry["agent"] == agent).unwrap()["tool"],
            "Terminal",
        );
        run(&["finish", "demo", agent, "traced"]);
    }
    run(&["pass", "demo", "done"]);
    assert_eq!(dashboard.board()["tasks"][0]["crew"], json!([]));
    run(&["work", "demo", "lead", "analyst", "check"]);
    emit(
        "PreToolUse",
        json!({"agent_id":null,"agent_type":null,"model":"gpt-6"}),
    );
    run(&["finish", "demo", "lead", "checked"]);
    run(&["back", "demo", "discovery", "revise"]);
    run(&["work", "demo", "worker", "analyst", "recheck"]);
    emit("SubagentStart", json!({"agent_id":null}));
    emit("PreToolUse", json!({"tool_name":"spawn_agent"}));
    let revisited = dashboard.board()["tasks"][0].clone();
    assert_eq!(list(&revisited["crew"]).len(), 1);
    assert_eq!(revisited["crew"][0]["confirmed"], false);
    assert_eq!(revisited["crew"][0]["models"], json!([]));
    let previous = list(&revisited["stages"][0]["participants"])
        .iter()
        .find(|job| job["agent"] == "worker")
        .unwrap();
    assert_eq!(previous["confirmed"], true);
    assert_eq!(previous["models"], json!(["gpt-6-luna"]));
    assert_eq!(
        previous["chat"],
        revisited["stages"][1]["participants"][0]["chat"]
    );
    assert_eq!(
        revisited["stages"][1]["participants"][0]["models"],
        json!(["gpt-6"])
    );
    let private = format!("{revisited}{}", read(&root, ".work/demo.events"));
    assert!(!private.contains("private-") && !private.contains("private "));

    run(&["start", "second", "feature", "another task"]);
    emit("SubagentStart", V::Null);
    assert!(!root.join(".work/second.events").exists());
    put(&root, ".work/broken.yaml", "[");
    symlink("demo.yaml", root.join(".work/link.yaml")).unwrap();
    let board = dashboard.board();
    assert_eq!(list(&board["tasks"]).len(), 2);
    assert_eq!(list(&board["errors"]).len(), 2);
    assert!(
        list(&board["errors"]).contains(&json!("broken"))
            && list(&board["errors"]).contains(&json!("link"))
    );

    let original = read(&root, ".work/demo.yaml");
    let event = json!({"at":"2026-01-01T00:00:00.000Z","stage":"discovery","action":"start","result":"goal"});
    let with = |key: &str, value: V| {
        let mut current = event.clone();
        current[key] = value;
        json!({"history":[current]})
    };
    let mut no_at = event.clone();
    no_at.as_object_mut().unwrap().remove("at");
    for invalid in [
        json!({"history":[]}),
        json!({"history":[no_at]}),
        with("at", json!("invalid")),
        json!({"goal":{"title":"demo"}}),
        with("result", json!({"note":"ok"})),
        with("role", json!({})),
    ] {
        let mut state = json!({"version":1,"change":"demo","route":"feature","stage":"requirements",
            "status":"active","goal":"goal","history":[event]});
        state
            .as_object_mut()
            .unwrap()
            .extend(invalid.as_object().unwrap().clone());
        put(&root, ".work/demo.yaml", &state.to_string());
        let data = dashboard.board();
        let ids: Vec<_> = list(&data["tasks"])
            .iter()
            .map(|task| task["id"].clone())
            .collect();
        assert_eq!(ids, [json!("second")]);
        let mut errors = list(&data["errors"])
            .iter()
            .map(|error| error.as_str().unwrap())
            .collect::<Vec<_>>();
        errors.sort_unstable();
        assert_eq!(errors, ["broken", "demo", "link"]);
    }
    let mut payload = event;
    payload["result"] = json!({});
    put(&root, ".work/second.events", &format!("{payload}\n"));
    let board = dashboard.board();
    let second = list(&board["tasks"])
        .iter()
        .find(|task| task["id"] == "second")
        .unwrap();
    assert_eq!(list(&second["events"]).len(), 1);
    put(&root, ".work/demo.yaml", &original);
    assert_eq!(list(&dashboard.board()["tasks"]).len(), 2);

    run(&[
        "start",
        "local",
        "bugfix",
        "Small fix",
        "--mode",
        "solo",
        "--size",
        "small",
    ]);
    let local = || {
        list(&dashboard.board()["tasks"])
            .iter()
            .find(|task| task["id"] == "local")
            .unwrap()
            .clone()
    };
    let stages = |task: &V| {
        list(&task["stages"])
            .iter()
            .map(|stage| stage["name"].clone())
            .collect::<Vec<_>>()
    };
    let stage_names = |names: &[&str]| names.iter().map(|name| json!(name)).collect::<Vec<_>>();
    assert_eq!(
        stages(&local()),
        stage_names(&["implement", "verify", "deliver"])
    );
    assert_eq!(local()["crew"], json!([]));
    run(&["back", "local", "design", "Scope expanded"]);
    assert_eq!(
        stages(&local()),
        stage_names(&["diagnose", "design", "implement", "verify", "deliver"])
    );
}

fn execution(stages: V, events: V) -> V {
    js("const {stageExecution}=await import('./.agents/scripts/execution.mjs');\n
        const result=stageExecution(input.stages,input.events);return {stages:input.stages,events:input.events,result};",
        json!({"stages":stages,"events":events}))
}

#[test]
fn completed_stages_keep_independent_chats_and_launches_past_activity_window() {
    let stages = json!([{"name":"design"},{"name":"implement"}]);
    let base = json!({"agent":"lead","role":"architect","stage":"design","attempt":1,
        "context":"abcdabcdabcdabcd","action":"work","current":false});
    let change = |row: &V, extra: V| {
        let mut row = row.clone();
        row.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        row
    };
    let child = change(&base, json!({"agent":"/root/a"}));
    let mut events = vec![
        base.clone(),
        change(&base, json!({"role":"reviewer"})),
        change(
            &child,
            json!({"codex":true,"action":"spawn","model":"first"}),
        ),
        change(
            &child,
            json!({"codex":true,"action":"tool","model":"second"}),
        ),
    ];
    events.extend(std::iter::repeat_n(
        change(&child, json!({"codex":true,"action":"tool"})),
        110,
    ));
    events.push(change(&child, json!({"context":"1111222233334444"})));
    events.push(change(
        &base,
        json!({"stage":"implement","role":"implementer","attempt":2}),
    ));
    let mut last = change(&child, json!({"stage":"implement","attempt":2}));
    last.as_object_mut().unwrap().remove("context");
    events.push(last);
    let actual = execution(stages, json!(events));
    assert_eq!(actual["result"]["crew"], json!([]));
    assert_eq!(actual["result"]["execution"]["chats"], 2);
    assert_eq!(actual["result"]["execution"]["confirmed"], 1);
    let participants = list(&actual["stages"][0]["participants"]);
    let (lead, first, other) = (&participants[0], &participants[1], &participants[2]);
    assert_eq!(lead["roles"], json!(["architect", "reviewer"]));
    assert_eq!(lead["chat"], actual["stages"][1]["participants"][0]["chat"]);
    assert_eq!(first["models"], json!(["first", "second"]));
    assert_eq!(first["confirmed"], true);
    assert_ne!(first["chat"], other["chat"]);
    assert_eq!(other["confirmed"], false);
    assert!(actual["stages"][1]["participants"][1]["chat"].is_null());
    let output = actual.to_string();
    assert!(!output.contains("abcdabcd") && !output.contains("11112222"));
}

#[test]
fn assignment_from_separate_chat_finishes_existing_worker() {
    let actual = execution(
        json!([{"name":"verify"}]),
        json!([
            {"stage":"verify","agent":"review","attempt":1,"current":true,"action":"work"},
            {"stage":"verify","agent":"review","attempt":1,"current":true,
                "action":"finish","context":"abcdabcdabcdabcd","result":"Accepted"},
        ]),
    );
    let crew = list(&actual["result"]["crew"]);
    assert_eq!(crew.len(), 1);
    assert!(crew[0]["chat"].is_null());
    assert_eq!(crew[0]["result"], "Accepted");
    assert_eq!(crew[0]["confirmed"], false);
}

#[test]
fn verification_timing_is_separate_and_legacy_events_are_supported() {
    let (_temp, root) = project();
    let timing = json!({"level":"focused","reason":"Documentation changed","durationMs":200,
        "steps":[{"name":"Artifacts","durationMs":0,"status":"reused"}]});
    let event = |second, stage, action, extra: V| {
        let mut event = json!({"at":format!("2026-01-01T00:00:{second:02}.000Z"),"stage":stage,"action":action,"result":"Fixture"});
        if let Some(extra) = extra.as_object() {
            event.as_object_mut().unwrap().extend(extra.clone());
        }
        event
    };
    let mut negative = timing.clone();
    negative["durationMs"] = json!(-1);
    let mut slow = timing.clone();
    slow["durationMs"] = json!(5000);
    let history = vec![
        event(0, "design", "pass", V::Null),
        event(10, "implement", "block", json!({"status":"blocked"})),
        event(30, "implement", "resume", V::Null),
        event(45, "implement", "pass", V::Null),
        event(46, "verify", "verify", V::Null),
        event(47, "verify", "verify", json!({"verification":negative})),
        event(52, "verify", "verify", json!({"verification":slow})),
        event(53, "verify", "verify", json!({"verification":timing})),
    ];
    let task = json!({"version":1,"change":"demo","stage":"deliver","route":"improvement",
        "goal":"Demo","status":"active","history":history});
    put(&root, ".work/demo.yaml", &task.to_string());
    let board = js(
        r#"
        const {board}=await import('./.agents/scripts/dashboard.mjs');
        const {writeReport}=await import('./.agents/scripts/report.mjs');
        process.chdir(input.root);
        const result=board();
        writeReport(input.task);
        return result;
    "#,
        json!({"root":root,"task":task}),
    );
    assert_eq!(board["errors"], json!([]));
    assert_eq!(list(&board["tasks"]).len(), 1);
    let task = &board["tasks"][0];
    assert_eq!(
        task["timing"],
        json!({"implementationMs":25000,"verificationMs":5200,"attempts":2,"latest":timing})
    );
    assert_eq!(task["events"][0]["verification"], timing);
    assert!(task["events"][2]["verification"].is_null());
    assert!(task["events"][3]["verification"].is_null());
    let report = read(&root, ".work/reports/demo/report.md");
    assert!(report.contains("Focused · 200 ms"));
    assert!(report.contains("Artifacts · reused · 0 ms"));
}
