use crate::common::*;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    process::Command,
};

#[test]
fn recover_preflight_after_missing_tool() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let stub = |path: &str, script: &str| {
        put(cwd, path, &format!("#!/bin/sh\n{script}\n"));
        fs::set_permissions(cwd.join(path), fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub("bin/node", "echo v24.18.0");
    stub(
        "bin/pnpm",
        r#"if [ "$1" = "--version" ]; then echo "11.25.0"; else cargo --version && : > ran; fi"#,
    );
    stub("cargo-home/bin/cargo", "echo cargo 1.98.0");
    let mut cmd = Command::new(crate::common::binary());
    cmd.current_dir(cwd)
        .env_clear()
        .env("PATH", cwd.join("bin"))
        .env("CARGO_HOME", cwd.join("cargo-home"))
        .args(["preflight", "--run", "check:project"]);
    let failure = checked(&mut cmd, 1);
    assert!(
        regex::Regex::new("rustc.*missing")
            .unwrap()
            .is_match(&failure),
        "{failure}"
    );
    assert!(!cwd.join("ran").exists());
    stub("cargo-home/bin/rustc", "echo rustc 1.98.0");
    assert!(checked(&mut cmd, 0).contains("cargo 1.98.0"));
    assert!(cwd.join("ran").is_file());
}

#[test]
fn compare_workspace_runner_outcomes() {
    let observe = |native| {
        let (_temp, root) = project();
        symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
        let start = |status| {
            let (bin, entry) = if native {
                (crate::common::binary(), "workflow")
            } else {
                ("node", ".agents/scripts/workflow.mjs")
            };
            checked(
                Command::new(bin).current_dir(&root).args([
                    entry,
                    "start",
                    "demo",
                    "feature",
                    "Save a title",
                    "--mode",
                    "solo",
                    "--worktree",
                    "off",
                ]),
                status,
            );
        };
        start(0);
        let before = state(&root, "demo");
        start(1);
        assert_eq!(before, state(&root, "demo"));
        assert!(!root.join(".work/trees/demo").exists());
        ["change", "stage", "status"].map(|key| before[key].as_str().unwrap().to_owned())
    };
    let js = observe(false);
    assert_eq!(js, ["demo", "discovery", "active"]);
    assert_eq!(observe(true), js);
}

fn session_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let (t, r) = project();
    git(&r, &["init", "-q"]);
    git(&r, &["add", "."]);
    git(&r, &["commit", "-qm", "fixture"]);
    let home = t.path().join("home");
    fs::create_dir(&home).unwrap();
    (t, r, home)
}
fn request(
    host: &str,
    address: &str,
    origin: &str,
    bearer: &str,
    body: &str,
    expected: u16,
) -> serde_json::Value {
    use std::{
        io::{Read, Write},
        net::TcpStream,
    };
    let mut stream = TcpStream::connect(host).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
    let route = if body.is_empty() {
        "GET /api/state"
    } else {
        "POST /api/action"
    };
    write!(stream,"{route} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{origin}\r\nAuthorization: Bearer {bearer}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    assert!(raw.starts_with(&format!("HTTP/1.1 {expected} ")), "{raw}");
    serde_json::from_str::<serde_json::Value>(raw.split_once("\r\n\r\n").unwrap().1).unwrap()
}
#[test]
fn authenticate_a_workspace_action_without_widening_access() {
    let (_tmp, root, home) = session_fixture();
    let session = WorkspaceSession::start(&root, &home);
    let (host, secret) = session.credentials();
    let view = request(host, host, host, secret, "", 200);
    let action =
        serde_json::json!({"action":"pause","requestId":"request-id","revision":view["revision"]})
            .to_string();
    request(host, "other", host, secret, &action, 403);
    request(host, host, "other", secret, &action, 403);
    request(host, host, host, "invalid", &action, 401);
    request(host, host, host, secret, "[]", 400);
    assert_eq!(
        request(host, host, host, secret, "", 200)["revision"],
        view["revision"]
    );
    assert_eq!(request(host, host, host, secret, &action, 200)["ok"], true);
    assert_eq!(request(host, host, host, secret, "", 200)["paused"], true);
}
#[test]
fn recover_a_workspace_run_without_duplicate_writes() {
    let (_tmp, root, home) = session_fixture();
    let session = WorkspaceSession::start(&root, &home);
    let (host, token) = session.credentials();
    let send = |key: &str, body: &str, status| request(host, host, host, key, body, status);
    let view = send(token, "", 200);
    assert_eq!(view["canWrite"], true, "{view}");
    let body =
        serde_json::json!({"requestId":"pause-0001","action":"pause","revision":view["revision"]})
            .to_string();
    assert_eq!(send(token, &body, 200)["ok"], true);
    send(token, &body.replace("pause-0001", "pause-0002"), 409);
    let old_token = token.to_owned();
    drop(session);
    let next = WorkspaceSession::start(&root, &home);
    let (host, token) = next.credentials();
    let send = |key: &str, body: &str, status| request(host, host, host, key, body, status);
    send(&old_token, "", 401);
    assert_eq!(send(token, "", 200)["paused"], true);
    assert_eq!(send(token, &body, 200)["ok"], true);
    send(token, &body.replace("\"pause\"", "\"resume\""), 400);
}
#[test]
fn run_equivalent_coverage_from_cargo() {
    for dir in ["tests", "workspace/tests"] {
        for entry in fs::read_dir(repo().join(dir)).unwrap() {
            let file = entry.unwrap().file_name();
            assert!(
                !file.to_string_lossy().ends_with(".test.mjs"),
                "Orphan Node suite {file:?}"
            );
        }
    }
    let output=checked(Command::new("node").current_dir(repo()).args(["--input-type=module","-e",r#"
        import {checkBatches} from './.agents/scripts/check-inventory.mjs';
        const inventory=['check','ci'].flatMap(mode=>checkBatches('harness',mode,[],process.cwd(),{}).flat(2));
        console.log(JSON.stringify(inventory.filter(s=>s.testRunner)));
    "#]),0);
    let steps: Vec<serde_json::Value> = serde_json::from_str(&output).unwrap();
    assert_eq!(steps.len(), 4);
    for step in steps {
        assert_eq!(step["file"], "cargo");
        assert_eq!(step["requireCargoTests"], true);
        let args = step["args"].as_array().unwrap();
        assert!(args.iter().any(|arg| arg == "--locked"));
        if step["name"] == "Generated project and browser" {
            assert!(args.iter().any(|arg| arg == "--ignored"));
            assert!(args.iter().any(|arg| arg == "bootstrap"));
        }
    }
}
