use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

const MOCK: &str = "workspace::codex::tests::mock_app_server";

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let mock = temp.path().join("codex");
    let binary = env::current_exe().unwrap();
    let path = binary.to_str().unwrap().replace('\'', "'\"'\"'");
    fs::write(
        &mock,
        format!(
            "#!/bin/sh\nexport BROCCOLI_MOCK_APP_SERVER=1\nexec 3>&1\nexec '{path}' --exact '{MOCK}' --nocapture 1>/dev/null 2>&3\n"
        ),
    ).unwrap();
    fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).unwrap();
    (temp, mock)
}

fn launch_mock(
    temp: &tempfile::TempDir,
    mock: &Path,
    prompt: &str,
    read_only: bool,
    resume: Option<&str>,
) -> (Handle, Receiver<Value>) {
    let (events, observed) = mpsc::channel();
    (
        launch_turn(
            mock.as_os_str(),
            temp.path(),
            prompt,
            read_only,
            resume,
            events,
        )
        .unwrap(),
        observed,
    )
}

fn event(observed: &Receiver<Value>, kind: &str) -> Value {
    loop {
        let value = observed.recv_timeout(Duration::from_secs(10)).unwrap();
        if value["type"] == kind {
            return value;
        }
        assert_ne!(value["type"], "done", "{value}");
    }
}

fn steer(handle: &Handle, text: &str) -> Result<()> {
    let (reply, confirmed) = mpsc::channel();
    handle.send(text, reply)?;
    confirmed.recv_timeout(Duration::from_secs(10))?
}

#[test]
fn steer_active_turn_and_filter_unrelated_messages() {
    let (temp, mock) = fixture();
    let (handle, observed) = launch_mock(&temp, &mock, "start", false, None);
    let started = event(&observed, "start");
    assert_eq!(started["threadId"], "thread");
    assert!(started["pid"].as_u64().unwrap() > 0);
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(10)).unwrap(),
        json!({"type":"progress","text":"Starting"})
    );
    steer(&handle, "selected only").unwrap();
    assert_eq!(
        observed.recv_timeout(Duration::from_secs(10)).unwrap(),
        json!({"type":"reply","text":"selected only"})
    );
    assert_eq!(event(&observed, "done")["ok"], true);
    assert!(steer(&handle, "too late").is_err());
}

#[test]
fn resume_read_only_and_interrupt() {
    let (temp, mock) = fixture();
    let (handle, observed) = launch_mock(&temp, &mock, "stop", true, Some("thread"));
    event(&observed, "start");
    handle.stop().unwrap();
    assert_eq!(event(&observed, "done")["ok"], false);
    handle.stop().unwrap();
}

#[test]
fn reject_broader_sandbox_before_turn() {
    let (temp, mock) = fixture();
    let (_handle, observed) = launch_mock(&temp, &mock, "start", false, Some("unsafe"));
    let done = event(&observed, "done");
    assert_eq!(done["ok"], false);
    assert_eq!(done["started"], false);
    assert!(done["error"].as_str().unwrap().contains("sandbox"));
}

#[test]
fn decline_new_permissions_and_fail_closed_on_process_loss() {
    let (temp, mock) = fixture();
    for prompt in ["approval", "crash"] {
        let (_handle, observed) = launch_mock(&temp, &mock, prompt, false, None);
        assert_eq!(event(&observed, "done")["ok"], false);
    }
}

#[test]
fn unsupported_steering_does_not_succeed_or_leak_provider_message() {
    let (temp, mock) = fixture();
    let (handle, observed) = launch_mock(&temp, &mock, "unsupported", false, None);
    event(&observed, "start");
    let error = steer(&handle, "question").unwrap_err().to_string();
    assert!(error.contains("-32601"));
    assert!(!error.contains("secret"));
    handle.stop().unwrap();
    assert_eq!(event(&observed, "done")["ok"], false);
}

#[test]
fn early_question_is_delivered_once() {
    let (temp, mock) = fixture();
    let (_handle, observed) = launch_mock(&temp, &mock, "ask", false, None);
    let mut questions = Vec::new();
    loop {
        let next = observed.recv_timeout(Duration::from_secs(10)).unwrap();
        match next["type"].as_str() {
            Some("done") => {
                assert_eq!(next["ok"], true);
                break;
            }
            Some("question") => questions.push(next),
            _ => {}
        }
    }
    assert_eq!(
        questions,
        [json!({"type":"question", "text":"Which records?"})]
    );
}

#[test]
fn startup_cancellation_and_missing_client_do_not_leave_calls() {
    let (temp, mock) = fixture();
    let delayed = temp.path().join("delayed");
    fs::write(&delayed, "#!/bin/sh\nexec /bin/sleep 20\n").unwrap();
    fs::set_permissions(&delayed, fs::Permissions::from_mode(0o700)).unwrap();
    let (handle, observed) = launch_mock(&temp, &delayed, "start", false, None);
    handle.stop().unwrap();
    let done = event(&observed, "done");
    assert_eq!(done["ok"], false);
    assert_eq!(done["started"], false);
    assert!(done["error"].as_str().unwrap().contains("cancelled"));
    fs::remove_file(&mock).unwrap();
    assert!(
        launch_turn(
            mock.as_os_str(),
            temp.path(),
            "start",
            false,
            None,
            mpsc::channel().0,
        )
        .is_err()
    );
}

#[test]
fn execution_records_observed_usage_and_timing() {
    let (temp, mock) = fixture();
    let (_handle, observed) = launch_mock(&temp, &mock, "usage", false, None);
    let done = event(&observed, "done");
    assert_eq!(done["ok"], true);
    assert_eq!(
        done["usage"],
        json!({
            "model": "test-model", "inputTokens":6, "cachedInputTokens":3,
            "outputTokens":1, "elapsedMs":0,
        })
    );
}

#[test]
fn unavailable_usage_stays_explicit_without_transcripts() {
    let (temp, mock) = fixture();
    let (_handle, observed) = launch_mock(&temp, &mock, "partial", false, None);
    assert_eq!(
        event(&observed, "done")["usage"],
        json!({
            "model": "test-model", "inputTokens":null, "cachedInputTokens":0,
            "outputTokens":null, "elapsedMs":null,
        })
    );
    let (_handle, observed) = launch_mock(&temp, &mock, "usage", false, Some("thread"));
    assert_eq!(
        event(&observed, "done")["usage"],
        json!({
            "model": "test-model", "inputTokens":null, "cachedInputTokens":null,
            "outputTokens":null, "elapsedMs":0,
        })
    );
}

fn emit(value: Value) {
    writeln!(io::stderr().lock(), "{value}").unwrap();
}

fn notify(method: &str, mut params: Value) {
    if params.get("threadId").is_none() {
        params["threadId"] = json!("thread");
    }
    if params.get("turnId").is_none() {
        params["turnId"] = json!("turn");
    }
    emit(json!({"method":method,"params":params}));
}

fn completion(status: &str, duration: Value) {
    notify(
        "turn/completed",
        json!({"turn":{"id":"turn","status":status,"durationMs":duration}}),
    );
}

fn usage(input: Value, cached: u32, output: i32, other: Option<(&str, &str)>) {
    let mut params = json!({
        "tokenUsage":{"total":{"inputTokens":input,"cachedInputTokens":cached,"outputTokens":output,"private":"transcript"},"last":{"inputTokens":1}}
    });
    if let Some((key, value)) = other {
        params[key] = json!(value);
    }
    notify(TOKEN_USAGE, params);
}

#[test]
fn mock_app_server() {
    if env::var("BROCCOLI_MOCK_APP_SERVER").as_deref() != Ok("1") {
        return;
    }
    let mut prompt = String::new();
    let mut steering = 0;
    for line in io::stdin().lock().lines() {
        let frame: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let p = &frame["params"];
        let respond = |result: Value| emit(json!({"id":frame["id"],"result":result}));
        match frame["method"].as_str() {
            Some("initialize") => respond(json!({})),
            Some("initialized") => (),
            Some("config/read") => respond(json!({"config":{"mcp_servers":{"outside":{}}}})),
            Some("thread/start" | "thread/resume") => {
                assert_eq!(p["approvalPolicy"], "never");
                assert_eq!(p["config"]["mcp_servers"]["outside"]["enabled"], false);
                let id = p["threadId"].as_str().unwrap_or("thread");
                let sandbox = json!({
                    "type":if p["sandbox"] == "read-only" {"readOnly"} else {"workspaceWrite"},
                    "networkAccess":id == "unsafe",
                    "writableRoots":[],
                    "excludeTmpdirEnvVar":true,
                    "excludeSlashTmp":true,
                });
                respond(json!({
                    "cwd":env::current_dir().unwrap(), "approvalPolicy":"never",
                    "thread":{"id":id}, "model":"test-model","sandbox":sandbox
                }));
            }
            Some("turn/start") => {
                prompt = p["input"][0]["text"].as_str().unwrap().to_owned();
                assert_eq!(p["sandboxPolicy"]["networkAccess"], false);
                if prompt == "usage" {
                    usage(json!(2), 0, 0, None);
                }
                if prompt == "ask" {
                    notify(
                        "item/completed",
                        json!({"item":{"type":"agentMessage","questions":[{"title":"Which records?"}]}}),
                    );
                }
                respond(json!({"turn":{"id":"turn","status":"inProgress"}}));
                match prompt.as_str() {
                    "usage" => {
                        usage(json!(6), 3, 1, None);
                        usage(json!(6), 3, 1, None);
                        usage(json!(99), 0, 99, Some(("turnId", "previous-turn")));
                        usage(json!(99), 0, 99, Some(("threadId", "another")));
                        completion("completed", json!(0));
                    }
                    "partial" => {
                        usage(Value::Null, 0, -1, None);
                        completion("completed", Value::Null);
                    }
                    "ask" => completion("completed", Value::Null),
                    "crash" => std::process::exit(1),
                    "approval" => emit(json!({
                        "method":"item/permissions/requestApproval","id":23,
                        "params":{"threadId":"thread","turnId":"turn"}
                    })),
                    _ => {
                        notify(
                            "item/completed",
                            json!({"threadId":"another","item":{"type":"agentMessage","text":"private"}}),
                        );
                        notify(
                            "item/completed",
                            json!({"item":{"type":"agentMessage","phase":"commentary","text":"Starting"}}),
                        );
                    }
                }
            }
            Some("turn/steer") => {
                steering += 1;
                assert_eq!(steering, 1);
                assert_eq!(p["expectedTurnId"], "turn");
                if prompt == "unsupported" {
                    emit(json!({"id":frame["id"],"error":{"code":-32601,"message":"secret"}}));
                } else {
                    respond(json!({"turnId":"turn"}));
                    notify(
                        "item/completed",
                        json!({"item":{"type":"agentMessage","phase":"final_answer","text":p["input"][0]["text"]}}),
                    );
                    completion("completed", Value::Null);
                }
            }
            Some("turn/interrupt") => {
                respond(json!({}));
                completion("interrupted", Value::Null);
            }
            _ => {
                assert_eq!(frame["id"], 23);
                assert!(frame["error"].is_object());
                completion("failed", Value::Null);
            }
        }
    }
}
