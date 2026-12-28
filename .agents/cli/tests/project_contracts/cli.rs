use super::*;
fn fixture() -> tempfile::TempDir {
    let tmp = tempdir().unwrap();
    let r = tmp.path();
    for f in [
        ".agents/stages",
        ".agents/workflows",
        ".agents/skill-sources.yaml",
        ".agents/role-sources.yaml",
        ".codex/agents",
        "ROADMAP.md",
    ] {
        copy(r, f)
    }
    fs::create_dir(r.join(".work")).unwrap();
    put(r, ".gitignore", ".work/\n");
    git(r, &["init", "-q"]);
    git(r, &["add", "."]);
    git(r, &["commit", "-qm", "test"]);
    tmp
}
fn command(r: &Path) -> Command {
    let mut c = Command::new(binary());
    c.current_dir(r)
        .env("BROCCOLI_NATIVE_ONLY", "1")
        .env_remove("BROCCOLI_STAGE_WORKER")
        .env_remove("BROCCOLI_EXPECT");
    c
}
fn native(r: &Path, args: &[&str]) -> String {
    checked(command(r).args(args), 0)
}
fn legacy(r: &Path, args: &[&str]) -> String {
    checked(
        Command::new("node")
            .current_dir(r)
            .arg(repo().join(format!(".agents/scripts/{}.mjs", args[0])))
            .args(&args[1..])
            .env("BROCCOLI_NATIVE_ONLY", "1")
            .env_remove("BROCCOLI_STAGE_WORKER")
            .env_remove("BROCCOLI_EXPECT"),
        0,
    )
}
#[test]
fn resume_a_workflow_after_a_lost_response() {
    let tmp = fixture();
    let r = tmp.path();
    let rev = git(r, &["rev-parse", "HEAD"]);
    let file = ".work/example.yaml";
    let initial=json!({"version":1,"change":"example","route":"feature","mode":"solo","stage":"implement","status":"active","revision":rev,"history":[{"action":"start"}]}).to_string();
    put(r, file, &initial);
    let mut event = json!({"action":"work","stage":"implement","agent":"lead","role":"lead","revision":rev,"attempt":0,"id":"one","result":"Review"});
    let text = event.to_string();
    let args = ["workflow", "event", "example", &text];
    event["result"] = json!("other");
    let conflict = event.to_string();
    let reject = || {
        assert!(
            checked(
                command(r).args(["workflow", "event", "example", &conflict]),
                1
            )
            .contains("Conflicting event ID")
        )
    };
    assert!(
        checked(command(r).args(args).env("BROCCOLI_STAGE_WORKER", "1"), 1)
            .contains("Stage workers")
    );
    put(r, ".work/example.writer", "busy");
    assert!(checked(command(r).args(args), 1).contains("Busy checkpoint"));
    fs::remove_file(r.join(".work/example.writer")).unwrap();
    assert_eq!(read(r, file), initial);
    native(r, &args);
    let saved = read(r, file);
    assert_eq!(state(r, "example")["history"].as_array().unwrap().len(), 2);
    assert!(native(r, &args).contains("Already recorded"));
    reject();
    assert_eq!(read(r, file), saved);
    assert!(legacy(r, &args).contains("Already recorded"));
    native(r, &["workflow", "finish", "example", "lead", "Reviewed"]);
    let mut closed = state(r, "example");
    let h = closed["history"].as_array_mut().unwrap();
    assert_eq!(h.len(), 3);
    h.push(json!({"action":"pass","stage":"deliver","result":"Shipped"}));
    closed["status"] = json!("done");
    closed["stage"] = json!("deliver");
    put(r, file, &closed.to_string());
    assert!(
        checked(command(r).args(args).env("BROCCOLI_EXPECT", "stale"), 1)
            .contains("Checkpoint or candidate changed")
    );
    assert!(native(r, &args).contains("Already recorded"));
    reject();
    assert!(
        checked(
            command(r).args(["workflow", "work", "example", "lead", "lead", "New work"]),
            1
        )
        .contains("Route completed")
    );
    assert_eq!(read(r, file), closed.to_string());
}
#[test]
fn read_and_validate_the_same_project() {
    let t = fixture();
    let r = t.path();
    for args in [
        &["plan", "Validate a project"][..],
        &["roadmap", "check"],
        &["roadmap", "next"],
        &["roadmap", "status"],
        &["workflow", "skills", "implement", "backend"],
        &["workflow", "roles", "verify"],
    ] {
        assert_eq!(native(r, args), legacy(r, args))
    }
}
#[test]
fn compare_generated_project_files_and_protect_an_existing_target() {
    let t = fixture();
    let r = t.path();
    let dest = r.join("native");
    let other = r.join("legacy");
    let args = [
        "generator",
        "create",
        "example",
        "--out",
        dest.to_str().unwrap(),
    ];
    native(r, &args);
    assert!(checked(command(r).args(args), 1).contains("already exists"));
    checked(
        Command::new("node")
            .arg(repo().join("scripts/broccoli.mjs"))
            .args(["create", "example", "--out"])
            .arg(&other)
            .current_dir(r),
        0,
    );
    for name in read(repo(), "templates/files.txt")
        .trim()
        .lines()
        .chain([".agents/VERSION", ".agents/managed.json"])
    {
        assert_eq!(read(&dest, name), read(&other, name), "{name}");
    }
    let yaml = |root: &Path| serde_saphyr::from_str::<V>(&read(root, "broccoli.yaml")).unwrap();
    assert_eq!(yaml(&dest), yaml(&other));
    native(&dest, &["roadmap", "check"]);
    checked(
        Command::new("cargo")
            .args([
                "check",
                "--locked",
                "--offline",
                "--manifest-path",
                ".agents/cli/Cargo.toml",
                "--target-dir",
            ])
            .arg(repo().join("target/broccoli-cli"))
            .current_dir(&dest),
        0,
    );
    native(
        &dest,
        &[
            "workflow",
            "start",
            "sample",
            "research",
            "Inspect",
            "--mode",
            "solo",
            "--worktree",
            "off",
        ],
    );
    assert!(native(&dest, &["workflow", "status", "sample"]).contains("Inspect"));
}
#[test]
fn record_native_research_and_recover_after_a_blocker() {
    let t = fixture();
    let r = t.path();
    put(r, "package.json", r#"{"version":"1.0.0"}"#);
    native(
        r,
        &[
            "workflow", "start", "trial", "research", "Inspect", "--mode", "solo",
        ],
    );
    native(r, &["workflow", "block", "trial", "No inputs"]);
    assert!(native(r, &["workflow", "status", "trial"]).contains("resolve the blocker"));
    native(r, &["workflow", "resume", "trial", "Found inputs"]);
    for word in ["Sources", "Evidence", "Comparison", "Conclusion"] {
        native(r, &["workflow", "pass", "trial", word]);
    }
    let s = state(r, "trial");
    assert_eq!(s["status"], "done");
    assert_eq!(s["history"].as_array().unwrap().len(), 7);
    let report = || read(r, ".work/reports/trial/report.md");
    let before = report();
    assert!(before.contains("Conclusion"));
    legacy(r, &["workflow", "report", "trial"]);
    assert_eq!(report(), before);
}
#[test]
fn replay_lead_events_across_runtimes_without_moving_twice() {
    let t = fixture();
    let r = t.path();
    let rev = git(r, &["rev-parse", "HEAD"]);
    native(
        r,
        &[
            "workflow", "start", "trial", "research", "Review", "--mode", "solo",
        ],
    );
    for (action, id) in [("block", "pause"), ("pass", "advance")] {
        if action == "pass" {
            native(r, &["workflow", "resume", "trial", "Resolved"]);
        }
        let current = state(r, "trial");
        let event=json!({"id":id,"stage":current["stage"],"attempt":current["history"].as_array().unwrap().len()-1,"action":action,"agent":"lead","revision":rev,"result":"Public evidence","usage":{"model":"local","inputTokens":20,"costUsd":0.000001}}).to_string();
        let args = ["workflow", "event", "trial", &event];
        native(r, &args);
        let before = read(r, ".work/trial.yaml");
        assert!(native(r, &args).contains("Already recorded"));
        assert!(legacy(r, &args).contains("Already recorded"));
        assert_eq!(read(r, ".work/trial.yaml"), before)
    }
    assert_eq!(state(r, "trial")["history"].as_array().unwrap().len(), 4);
}
#[test]
fn pin_workflow_extensions_and_reject_changed_stage_guides() {
    let t = fixture();
    let r = t.path();
    let ext = r.join(".broccoli");
    put(&ext, "config.yaml", "version: 1\nscopes: [media]\n");
    let guide = "stages/playback/CONTEXT.md";
    put(
        &ext,
        guide,
        "[qa](../../../.codex/agents/qa.toml) owns playback.",
    );
    put(
        &ext,
        "workflows/media-feature.yaml",
        "id: media-feature\nextends: feature\nscopes: [media]\nstages:\n  - {insert: playback, after: design}\n",
    );
    native(
        r,
        &[
            "workflow",
            "start",
            "studio",
            "adaptive",
            "Review playback",
            "--workflow",
            "media-feature",
            "--worktree",
            "off",
        ],
    );
    let before = read(r, ".work/studio.yaml");
    assert_eq!(state(r, "studio")["workflowOwners"]["playback"], "qa");
    legacy(r, &["workflow", "status", "studio"]);
    put(&ext, guide, "[qa](../../../.codex/agents/qa.toml) changed.");
    assert!(
        checked(command(r).args(["workflow", "pass", "studio", "Review"]), 1)
            .contains("extension changed")
    );
    assert_eq!(read(r, ".work/studio.yaml"), before);
}
mod rust_default {
    use super::*;
    #[test]
    fn build_on_first_use_and_rebuild_stale_inputs() {
        let t = tempdir().unwrap();
        let r = t.path();
        put(r, ".agents/cli/Cargo.toml", "");
        put(r, ".agents/scripts/roadmap.mjs", "console.log('js')");
        exec(
            r,
            "cargo",
            r#"#!/bin/sh
set -eu
echo "$@" >> builds
mkdir -p target/broccoli-cli/release
printf '%s\n' '#!/bin/sh' 'echo "native $1 $2"' > target/broccoli-cli/release/broccoli
chmod +x target/broccoli-cli/release/broccoli
"#,
        );
        let launch = |flag: &str, code| {
            checked(
                Command::new("sh")
                    .arg(repo().join(".agents/cli/run.sh"))
                    .args(["roadmap", "check"])
                    .current_dir(r)
                    .env(
                        "PATH",
                        format!("{}:{}", r.display(), std::env::var("PATH").unwrap()),
                    )
                    .env("BROCCOLI_USE_JS", flag)
                    .env("BROCCOLI_NATIVE_ONLY", ""),
                code,
            )
        };
        for _ in 0..2 {
            assert_eq!(launch("", 0).trim(), "native roadmap check");
        }
        assert_eq!(read(r, "builds").lines().count(), 1);
        fs::File::open(r.join("target/broccoli-cli/release/broccoli"))
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        put(r, ".agents/cli/src/main.rs", "changed");
        exec(r, "cargo", "#!/bin/sh\nexit 42\n");
        launch("", 42);
        assert_eq!(launch("1", 0).trim(), "js");
    }
}
