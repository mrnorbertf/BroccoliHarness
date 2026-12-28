// Exercise process exit codes, generated files and recovery across CLI launches.
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

const MAP: &str = "# Roadmap\n\n## Now\n\n## Next\n\n- `ship` (after demo) Publish result\n- `demo` Show example\n\n## Later\n\n- `later` Next version\n\n## Ideas\n\n- `idea` Try it\n\n## Done\n";

fn invoke(dir: &Path, args: &[&str], expected: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_broccoli"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        output.status.code(),
        Some(expected),
        "{args:?}: {stdout}{stderr}"
    );
    if expected == 0 { stdout } else { stderr }
}

struct Project {
    _dir: TempDir,
    root: PathBuf,
}
impl Project {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        invoke(dir.path(), &["generator", "create", "demo"], 0);
        let root = dir.path().join("demo");
        fs::write(
            root.join("pnpm-workspace.yaml"),
            "verifyDepsBeforeRun: false\n",
        )
        .unwrap();
        Self { _dir: dir, root }
    }
    fn read(&self) -> String {
        fs::read_to_string(self.root.join("ROADMAP.md")).unwrap()
    }
    fn write(&self, text: &str) {
        fs::write(self.root.join("ROADMAP.md"), text).unwrap()
    }
    fn run(&self, args: &[&str]) -> String {
        invoke(&self.root, args, 0)
    }
    fn fail(&self, args: &[&str]) -> String {
        invoke(&self.root, args, 1)
    }
    fn next(&self) -> String {
        self.run(&["roadmap", "next"])
    }
    fn active(&self) {
        assert!(
            self.read()
                .split_once("## Now")
                .unwrap()
                .1
                .trim_start()
                .starts_with("- `demo`")
        )
    }
    fn prepare(&self) {
        self.run(&["workflow", "start", "demo", "bugfix", "private note"]);
        self.active();
        assert!(!self.next().contains("ship"));
        for _ in 0..3 {
            self.run(&["workflow", "pass", "demo", "step"]);
        }
    }
    fn check(&self, code: i32) {
        fs::write(self.root.join("package.json"),json!({"private":true,"scripts":{"check:ci":format!("node -e \"process.exit({code})\"")}}).to_string()).unwrap();
    }
}

#[test]
fn generated_project_exposes_first_goal_and_both_commands_reject_duplicates() {
    let p = Project::new();
    assert!(p.read().contains("first-scenario"));
    assert!(!p.read().contains("pilot-workflow"));
    assert!(p.next().contains("first-scenario"));
    let broken = MAP.replace("`later`", "`demo`");
    p.write(&broken);
    let err = p.fail(&["roadmap", "check"]);
    assert!(err.contains("ROADMAP") && err.contains("duplicate demo"));
    p.fail(&["workflow", "check"]);
    assert_eq!(p.read(), broken);
}

#[test]
fn verification_retry_delivery_and_reopening() {
    let p = Project::new();
    p.write(MAP);
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&p.root)
            .status()
            .unwrap()
            .success()
    );
    p.check(1);
    p.fail(&["workflow", "start", "ship", "feature", "too soon"]);
    assert_eq!(p.read(), MAP);
    assert!(!p.root.join(".work/ship.yaml").exists());
    p.prepare();
    let active = p.read();
    p.fail(&["workflow", "verify", "demo", "broken"]);
    assert!(p.run(&["roadmap", "status"]).contains("blocked"));
    assert_eq!(p.read(), active);
    p.check(0);
    p.run(&["workflow", "resume", "demo", "retry"]);
    p.run(&["workflow", "verify", "demo", "private note"]);
    assert_eq!(p.read(), active);
    let revised = active.replace("example", "example 2");
    p.write(&revised);
    p.fail(&["workflow", "pass", "demo", "stale"]);
    p.run(&["workflow", "back", "demo", "verify", "recheck"]);
    p.run(&["workflow", "verify", "demo", "ok"]);
    p.run(&["workflow", "pass", "demo", "private note"]);
    let accepted = p.read();
    let done = accepted
        .split_once("## Done")
        .unwrap()
        .1
        .trim_start()
        .lines()
        .next()
        .unwrap();
    assert!(done.starts_with("- `demo` Show example 2") && done.contains("check:ci"));
    assert!(!accepted.contains("private note"));
    assert!(p.next().contains("ship"));
    p.write(&accepted.replace("Show example 2", "Show something else"));
    assert!(
        p.fail(&["roadmap", "check"])
            .contains("Accepted roadmap text changed")
    );
    assert!(!p.next().contains("ship"));
    let report = || {
        p.run(&["workflow", "report", "demo"]);
        fs::read_to_string(p.root.join(".work/reports/demo/report.md")).unwrap()
    };
    assert!(report().contains("Acceptance invalid"));
    p.write(&accepted);
    let text = report();
    assert!(text.contains("Verification 1 · Blocked") && text.contains("Verification retry"));
    assert!(!text.contains("Acceptance invalid"));
    p.run(&["workflow", "back", "demo", "implement", "fix"]);
    assert_eq!(p.read(), revised);
    assert!(!p.next().contains("ship"));
    p.run(&["workflow", "pass", "demo", "fixed"]);
    p.run(&["workflow", "verify", "demo", "ok"]);
    p.run(&["workflow", "pass", "demo", "accepted"]);
    fs::remove_dir_all(p.root.join(".work")).unwrap();
    assert!(p.next().contains("ship"));
    assert_eq!(p.read().matches("`demo`").count(), 1);
}

#[test]
fn unrelated_work_cannot_publish_local_notes() {
    let p = Project::new();
    p.write(MAP);
    assert!(
        p.fail(&["workflow", "start", "demo", "research", "question"])
            .contains("research")
    );
    p.run(&["workflow", "start", "research-demo", "research", "question"]);
    for _ in 0..4 {
        p.run(&["workflow", "pass", "research-demo", "finding"]);
    }
    p.run(&["workflow", "start", "small-fix", "bugfix", "private"]);
    assert_eq!(p.read(), MAP);
    p.write(&MAP.replace("## Next", "## Next\n\n- `research-demo` Taken ID"));
    assert!(!p.next().contains("research-demo"));
    p.run(&["workflow", "start", "demo", "feature", "implementation"]);
    p.active();
}

#[test]
fn delivery_detects_changes_before_git_init() {
    let p = Project::new();
    p.write(MAP);
    p.check(0);
    p.prepare();
    p.run(&["workflow", "verify", "demo", "ok"]);
    fs::write(p.root.join("apps/backend/src/main.rs"), "// changed").unwrap();
    assert!(
        p.fail(&["workflow", "pass", "demo", "stale"])
            .contains("verify")
    );
    p.active();
}

#[test]
fn indirect_prerequisites_and_lock_recovery() {
    let p = Project::new();
    p.write(
        &MAP.replace(
            "- `demo` Show example",
            "- `demo` (after prep) Show example",
        )
        .replace(
            "## Done",
            "## Done\n\n- `prep` (after later) Check preparation",
        ),
    );
    let next = p.next();
    assert!(!next.contains("ship") && !next.contains("demo"));
    p.fail(&["workflow", "start", "demo", "feature", "blocked"]);
    p.write(MAP);
    p.run(&["workflow", "start", "another", "research", "question"]);
    let lock = p.root.join(".work/roadmap.lock");
    fs::write(&lock, "held").unwrap();
    let args = ["workflow", "start", "demo", "feature", "retry"];
    p.fail(&args);
    assert_eq!(p.read(), MAP);
    assert!(!p.root.join(".work/demo.yaml").exists());
    fs::remove_file(lock).unwrap();
    p.run(&args);
    p.active();
}

mod acceptance_proof {
    use super::*;
    #[test]
    fn manual_done_cannot_mask_an_incomplete_verification() {
        let p = Project::new();
        p.write(MAP);
        p.run(&[
            "workflow",
            "start",
            "demo",
            "bugfix",
            "Keep acceptance visible",
        ]);
        p.write(
            &p.read()
                .replace("- `demo` Show example", "")
                .replace("## Done", "## Done\n\n- `demo` Show example"),
        );
        let blocked = || {
            assert!(p.fail(&["roadmap", "check"]).contains("demo"));
            assert!(!p.next().contains("ship"));
        };
        blocked();
        let status = p.run(&["roadmap", "status"]);
        assert!(status.lines().any(|line|line.contains("Now demo") && line.to_lowercase().contains("acceptance")));
        assert!(
            p.fail(&["workflow", "start", "ship", "bugfix", "Dependent"])
                .contains("demo")
        );
        assert!(!p.root.join(".work/ship.yaml").exists());
        let verify = json!({"action":"verify","stage":"verify","status":"active","revision":"candidate","verification":{"level":"full","steps":[{"name":"Suite","status":"passed"}]}});
        let done =
            json!({"action":"pass","stage":"deliver","status":"done","revision":"candidate"});
        let mut integration = verify.clone();
        integration["action"] = json!("integration");
        integration["status"] = json!("blocked");
        let mut histories = vec![
            json!([done]),
            json!([verify,{"action":"back"},done]),
            json!([verify, done, integration]),
        ];
        for (path, value) in [
            ("/status", json!("blocked")),
            ("/revision", json!("other")),
            ("/verification/steps/0/status", json!("failed")),
            ("/verification/steps/0/status", json!("skipped")),
        ] {
            let mut bad = verify.clone();
            *bad.pointer_mut(path).unwrap() = value;
            histories.push(json!([bad, done]));
        }
        let mut bad = verify;
        bad["application"] = json!({"status":"passed","recovery":{"failed":3}});
        histories.push(json!([bad, done]));
        for history in histories {
            let state = json!({"version":1,"change":"demo","route":"bugfix","status":"done","stage":"deliver","revision":"candidate","history":history});
            fs::write(p.root.join(".work/demo.yaml"), state.to_string()).unwrap();
            blocked();
        }
    }
}
