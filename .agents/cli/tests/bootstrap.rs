// The full CI lane runs this target separately, after the UI build.
#[path = "harness_flows/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "harness_flows/javascript.rs"]
mod javascript;
use common::*;
use javascript::js;
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind},
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
};
use tempfile::tempdir;
#[path = "browser/dashboard.rs"]
mod dashboard;
#[path = "browser/workspace.rs"]
mod workspace;

fn browser_config(root: &Path) {
    let port = match TcpListener::bind(("127.0.0.1", 5173)) {
        Ok(_) => 5173,
        Err(e) if e.kind() == ErrorKind::AddrInUse => TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port(),
        Err(e) => panic!("{e}"),
    };
    let file = "playwright.config.ts";
    let url = format!("http://127.0.0.1:{port}");
    let mut command = "vite apps/web".to_owned();
    if port != 5173 {
        let source = read(root, file);
        let old = "http://127.0.0.1:5173";
        assert_eq!(source.matches(old).count(), 2);
        assert_eq!(source.matches("\"vite apps/web\"").count(), 1);
        command = format!("vite apps/web --port {port}");
        put(
            root,
            file,
            &source
                .replace(old, &url)
                .replace("\"vite apps/web\"", &format!("\"{command}\"")),
        );
    }
    let config = js(
        "const {pathToFileURL}=await import('node:url');return (await import(pathToFileURL(input))).default",
        json!(root.join(file)),
    );
    let settings = &config["use"];
    assert_eq!(settings["baseURL"], url);
    assert!(
        config["webServer"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["command"] == command && s["url"] == url)
    );
    assert_eq!(settings["browserName"], "chromium");
    assert_eq!(settings["headless"], true);
    for key in ["channel", "connectOptions", "storageState"] {
        assert!(settings.get(key).is_none())
    }
    assert!(settings["launchOptions"].get("executablePath").is_none());
}

fn capture(cwd: &Path) {
    let t = tempdir().unwrap();
    let dir = t.path();
    let observe = |phase: &str| {
        js(
            r#"const {observeCapture}=await import('./tests/capture.browser.mjs');
 try{return await observeCapture(...input)}catch(e){return {error:e.message}}"#,
            json!([cwd, dir, phase]),
        )
    };
    let observed = observe("initial");
    assert!(observed["ds"].is_string(), "{observed}");
    let inspect = |stale: bool| {
        js(
            r#"const {screenshots}=await import('./.agents/scripts/ui-review.mjs');
 process.chdir(input.dir);const {state,ds}=input.observed;if(input.stale)state.revision='stale';
 try{return screenshots(state,ds).length}catch(e){return e.message}"#,
            json!({"dir":dir,"stale":stale,"observed":observed}),
        )
    };
    assert_eq!(inspect(false), 8);
    assert!(inspect(true).as_str().unwrap().contains("revision"));
    let base = dir.join("changes/demo/approved");
    fs::create_dir_all(&base).unwrap();
    let images = dir.join(".work/ui-review/demo");
    fs::copy(
        images.join("tasks-initial-wide.png"),
        base.join("tasks-success-wide.png"),
    )
    .unwrap();
    assert!(observe("changed")["ds"].is_string());
    assert!(
        images
            .join("tasks-success-wide-detail.png")
            .metadata()
            .unwrap()
            .len()
            > 100
    );
    let error = inspect(false);
    let msg = error.as_str().unwrap();
    assert!(msg.contains("reviewed") || msg.contains("digest"));
    assert!(
        observe("failure")["error"]
            .as_str()
            .unwrap()
            .contains("Reproduction")
    );
    let failures: Vec<_> = fs::read_dir(images)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("failure-")
        })
        .collect();
    assert_eq!(failures.len(), 2);
    for folder in failures {
        assert_eq!(
            serde_json::from_str::<V>(&read(&folder, "reproduce.json")).unwrap()["actual"],
            "Saved"
        );
        assert!(folder.join("failure.png").metadata().unwrap().len() > 100);
    }
    assert!(inspect(false).is_string());
}
fn verify_proof(root: &Path, evidence: &Path) {
    let proof = |dir: &Path, sha: &str| {
        js(
            r#"const {applicationProof}=await import(input.cwd+'/.agents/scripts/application-proof.mjs');
 const actor={};const message=applicationProof({...input,actor,state:{change:"bootstrap"}});
 return {actor,message}"#,
            json!({"cwd":root,"sha":sha,"evidenceDir":dir}),
        )
    };
    let result = proof(evidence, "bootstrap");
    assert!(result.get("message").is_none(), "{result}");
    assert_eq!(
        result["actor"]["application"]["integrations"][0]["mode"],
        "real"
    );
    assert!(
        proof(evidence, "different-candidate")["message"]
            .as_str()
            .unwrap()
            .contains("candidate")
    );
    let failed = tempdir().unwrap();
    let file = "application-proof.v1.json";
    let mut data: V = serde_json::from_str(&read(evidence, file)).unwrap();
    data["recovery"]["failed"] = json!(3);
    put(failed.path(), file, &data.to_string());
    assert!(
        proof(failed.path(), "bootstrap")["message"]
            .as_str()
            .unwrap()
            .contains("failed count 3")
    );
    for width in [390u32, 1440] {
        for step in 1..=4 {
            let file = format!("health-{width}-{step}-try-1");
            let png = fs::read(evidence.join(format!("{file}.png"))).unwrap();
            assert_eq!(&png[1..4], b"PNG");
            assert_eq!(png[16..20], width.to_be_bytes());
            let note: V = serde_json::from_str(&read(evidence, &format!("{file}.json"))).unwrap();
            assert!(
                note["action"]
                    .as_str()
                    .unwrap()
                    .contains(&width.to_string())
            );
            for key in ["expected", "observed"] {
                assert!(note[key].as_str().is_some_and(|s| !s.is_empty()), "{note}")
            }
        }
    }
}
fn workspace_ui(root: &Path) {
    let home = tempdir().unwrap();
    let session = WorkspaceSession::start(root, home.path());
    workspace::verify(root, &session.address);
}
fn pnpm(root: &Path, args: &[&str]) {
    let status = Command::new("pnpm")
        .args(args)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "pnpm {args:?}: {status}");
}
fn feedback(root: &Path, dir: &Path) {
    assert!(
        checked(
            Command::new("pnpm")
                .current_dir(root)
                .args(["feedback", "report"]),
            0
        )
        .contains("workflow.block")
    );
    pnpm(root, &["feedback", "export"]);
    let file = root.join(".work/feedback-export.json");
    let review = |args: &[&str]| {
        checked(
            Command::new("node")
                .current_dir(dir)
                .arg(repo().join("scripts/feedback.mjs"))
                .args(args),
            0,
        )
    };
    review(&["import", file.to_str().unwrap(), "--slot", "1"]);
    let result = review(&["review"]);
    assert!(
        result
            .split_once("Imported feedback")
            .is_some_and(|(_, s)| s.contains("workflow.block"))
    );
    review(&["connect", root.to_str().unwrap(), "--slot", "1"]);
    let before = fs::read(&file).unwrap();
    pnpm(
        root,
        &[
            "feedback",
            "add",
            "two",
            "correction",
            "example.note",
            "Private fixture note",
            "--cause",
            "Private fixture cause",
            "--proposal",
            "Private fixture proposal",
        ],
    );
    review(&["collect"]);
    assert_eq!(fs::read(file).unwrap(), before);
    let log = read(dir, ".work/feedback-imports/1.json");
    assert!(
        log.contains("note.correction")
            && !log.contains("Private fixture")
            && !log.contains("example.note")
    );
}

#[test]
#[ignore = "mandatory in the separate generated-project CI lane after Workspace build"]
fn generated_project_and_browser() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("pilot");
    checked(
        Command::new(binary())
            .current_dir(repo())
            .args([
                "generator",
                "create",
                "--config",
                "examples/reading-list.yaml",
                "--out",
            ])
            .arg(&root),
        0,
    );
    for args in [
        &["preflight"][..],
        &["setup"],
        &["roadmap", "check"],
        &["roadmap", "next"],
        &["feedback", "report"],
        &["feedback", "review"],
        &["roles:check"],
        &["workflow", "roles", "verify", "api,web"],
    ] {
        pnpm(&root, args);
    }
    browser_config(&root);
    pnpm(
        &root,
        &["exec", "playwright", "install", "--only-shell", "chromium"],
    );
    capture(&root);
    workspace_ui(&root);
    let evidence = std::env::var_os("BROCCOLI_EVIDENCE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.path().join("captures"));
    fs::create_dir_all(&evidence).unwrap();
    let status = Command::new("pnpm")
        .current_dir(&root)
        .arg("check:ci")
        .env("BROCCOLI_EVIDENCE_DIR", &evidence)
        .env("BROCCOLI_CANDIDATE", "bootstrap")
        .status()
        .unwrap();
    assert!(status.success());
    verify_proof(&root, &evidence);
    dashboard::verify(&root);
    feedback(&root, dir.path());
}
