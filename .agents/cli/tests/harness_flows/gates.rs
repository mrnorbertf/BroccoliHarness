//! Native CLI boundaries. The check inventory remains in check_runner.
use crate::common::{git, project, put, read, run};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

fn output_matches(output: &str, pattern: &str) {
    assert!(
        Regex::new(pattern).unwrap().is_match(output),
        "{pattern}: {output}"
    );
}

fn invoke(command: &mut Command, status: i32) -> Output {
    let output = command.output().expect("fixture process");
    assert_eq!(
        output.status.code(),
        Some(status),
        "{command:?}\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn executable(root: &Path, file: &str, body: &str) {
    put(root, file, body);
    fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o755)).unwrap();
}

fn sorted<T: Ord>(mut values: Vec<T>) -> Vec<T> {
    values.sort_unstable();
    values
}

const MOCK_TOOL: &str = r#"#!/bin/sh
test -z "${BROCCOLI_CHECK_TIMINGS_FILE+x}" || exit 20
entry=${0##*/}
for arg do entry="$entry $arg"; done
printf '%s\n' "$entry" >> "$TRACE"
for arg do
    if [ "$arg" = '.agents/cli/Cargo.toml' ] && [ -z "$EMPTY_NATIVE" ]; then
        printf '%s\n' 'test rust_test_runtime::fixture ... ok'
    fi
    if [ "$arg" = playwright ] && [ -n "$SERVER_LOG" ]; then
        if [ -z "$SERVER_STDOUT" ]; then exec 1>&2; fi
        printf '%.7s' "$SERVER_LOG"
        sleep 0.02
        printf '%s' "${SERVER_LOG#???????}"
    fi
    if [ "$arg" = "$FAIL" ]; then exit 1; fi
done
"#;

struct Gates {
    root: TempDir,
}

impl Gates {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for tool in ["pnpm", "cargo"] {
            executable(root.path(), tool, MOCK_TOOL);
        }
        Self { root }
    }

    fn put(&self, path: &str, body: &str) {
        put(self.root.path(), path, body);
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)], expected: i32) -> Output {
        let root = self.root.path();
        let path = std::env::join_paths(std::iter::once(root.to_owned()).chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
        ))
        .unwrap();
        invoke(
            Command::new(crate::common::binary())
                .args(["check-runner"])
                .args(args)
                .current_dir(root)
                .env_remove("NODE_TEST_CONTEXT")
                .env_remove("BROCCOLI_SCENARIO_ID")
                .env("BROCCOLI_EVIDENCE_VERSION", "2")
                .env("PATH", path)
                .env("TRACE", root.join("trace"))
                .env("BROCCOLI_CHECK_TIMINGS_FILE", root.join("timings"))
                .envs(env.iter().copied()),
            expected,
        )
    }

    fn commands(&self) -> Vec<String> {
        read(self.root.path(), "trace")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn timings(&self) -> Vec<Value> {
        read(self.root.path(), "timings")
            .lines()
            .map(|row| serde_json::from_str(row).unwrap())
            .collect()
    }
}

const BUILDS: [&str; 3] = [
    "cargo build --locked",
    "pnpm --filter web build",
    "pnpm dashboard:build",
];
const PLAYWRIGHT: &str = "pnpm exec playwright test";

#[test]
fn product_ci_runs_checks_once_with_builds_before_playwright() {
    let f = Gates::new();
    f.run(&["product", "check"], &[], 0);
    f.run(&["product", "ci"], &[], 0);
    let commands = f.commands();
    let expected = [
        "pnpm plan",
        "pnpm workflow check",
        "pnpm artifacts:validate",
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets --locked -- -D warnings",
        "cargo test --workspace --locked",
        "pnpm --filter web check",
        PLAYWRIGHT,
    ]
    .into_iter()
    .chain(BUILDS);
    assert_eq!(
        sorted(commands.clone()),
        sorted(expected.map(str::to_owned).collect())
    );
    let playwright = commands.iter().position(|cmd| cmd == PLAYWRIGHT).unwrap();
    for build in BUILDS {
        assert!(commands.iter().position(|cmd| cmd == build).unwrap() < playwright);
    }
    let rows = f.timings();
    assert_eq!(rows.len(), commands.len());
    assert!(
        rows.iter()
            .all(|row| row["status"] == "passed" && row["durationMs"].is_u64())
    );
}

#[test]
fn harness_full_checks_include_workspace_and_generated_project() {
    let f = Gates::new();
    f.put(
        "tests/fixture.test.mjs",
        "console.log('Harness fixture ran');\n",
    );
    f.put(
        "tests/bootstrap.mjs",
        "console.log('Generated fixture ran');\n",
    );
    let check = f.run(&["harness", "check"], &[], 0);
    assert!(String::from_utf8_lossy(&check.stdout).contains("Harness fixture ran"));
    let ci = f.run(&["harness", "ci"], &[], 0);
    assert!(String::from_utf8_lossy(&ci.stdout).contains("Generated fixture ran"));
    assert_eq!(
        sorted(f.commands()),
        [
            "cargo test --locked --manifest-path .agents/cli/Cargo.toml --target-dir target/broccoli-cli -- --format pretty",
            "pnpm artifacts:validate",
            "pnpm workspace:build",
            "pnpm workspace:test",
        ]
    );
    assert!(
        f.timings()
            .iter()
            .any(|row| row["name"] == "Generated project and browser" && row["status"] == "passed")
    );
}

mod rust_test_runtime {
    use super::*;

    #[test]
    fn cli_and_native_failures_surface_in_ci() {
        let f = Gates::new();
        f.put("tests/fixture.test.mjs", "console.log('ok');\n");
        for env in [("EMPTY_NATIVE", "1"), ("FAIL", ".agents/cli/Cargo.toml")] {
            f.run(&["harness", "check"], &[env], 1);
            let rows = f.timings();
            assert_eq!(
                rows.iter()
                    .rfind(|row| row["name"] == "Rust tests")
                    .unwrap()["status"],
                "failed"
            );
        }
    }
}

#[test]
fn focused_browser_stops_after_failed_build() {
    let f = Gates::new();
    f.run(
        &["product", "focused", "web", "browser"],
        &[("FAIL", "build")],
        1,
    );
    let commands = f.commands();
    assert!(commands.iter().any(|cmd| cmd == "pnpm --filter web check"));
    assert!(commands.iter().all(|cmd| cmd != PLAYWRIGHT));
    assert!(
        f.timings()
            .iter()
            .any(|row| row["name"] == "Web build" && row["status"] == "failed")
    );
}

#[test]
fn focused_docs_reject_broken_changed_markdown_before_product_tests() {
    let f = Gates::new();
    f.put("README.md", "[Broken](missing.md)\n");
    let output = f.run(
        &["product", "focused", "docs"],
        &[("BROCCOLI_DOC_FILES", r#"["README.md"]"#)],
        1,
    );
    output_matches(
        &String::from_utf8_lossy(&output.stderr),
        r"README\.md.*missing\.md",
    );
    assert_eq!(
        sorted(f.commands()),
        ["pnpm artifacts:validate", "pnpm roadmap check"]
    );
    assert!(
        f.timings()
            .iter()
            .any(|row| row["name"] == "Markdown" && row["status"] == "failed")
    );
}

#[test]
fn quick_checks_limit_changed_files_and_execute_rust_formatting() {
    let f = Gates::new();
    f.run(
        &["product", "quick", "web", "rust"],
        &[(
            "BROCCOLI_QUICK_FILES",
            r#"["apps/web/src/view.tsx","apps/web/index.html","README.md"]"#,
        )],
        0,
    );
    assert_eq!(
        sorted(f.commands()),
        [
            "cargo fmt --all -- --check",
            "pnpm --filter web exec biome check src/view.tsx",
            "pnpm artifacts:validate",
            "pnpm plan",
            "pnpm roadmap check",
            "pnpm workflow check",
        ]
    );
}

#[test]
fn unknown_focused_groups_fail_closed() {
    let f = Gates::new();
    let output = f.run(&["product", "focused", "typo"], &[], 1);
    output_matches(&String::from_utf8_lossy(&output.stderr), "(?i)check group");
}

#[test]
fn full_verification_rejects_broken_docs_before_expensive_checks() {
    let f = Gates::new();
    f.put("README.md", "[Broken](missing.md)\n");
    let output = f.run(
        &["product", "check"],
        &[("BROCCOLI_DOC_FILES", r#"["README.md"]"#)],
        1,
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("unavailable Markdown link"));
    assert_eq!(f.commands(), ["pnpm artifacts:validate"]);
}

#[test]
fn removed_documentation_cannot_leave_a_broken_inbound_link() {
    let f = Gates::new();
    f.put("README.md", "[Moved](before.md)\n");
    let output = f.run(
        &["product", "focused", "docs"],
        &[("BROCCOLI_DOC_FILES", r#"["before.md"]"#)],
        1,
    );
    output_matches(
        &String::from_utf8_lossy(&output.stderr),
        r"README\.md.*before\.md",
    );
}

#[test]
fn full_retry_requires_every_build_before_playwright() {
    let f = Gates::new();
    let priority = [
        ("BROCCOLI_FAILED_CHECKS", "API build"),
        ("BROCCOLI_REUSE", "API build,Playwright"),
    ];
    let mut failing = priority.to_vec();
    failing.push(("FAIL", "build"));
    f.run(&["product", "ci"], &failing, 1);
    let builds = sorted(BUILDS.map(str::to_owned).to_vec());
    assert_eq!(sorted(f.commands()), builds);
    f.run(&["product", "ci"], &priority, 0);
    let commands = f.commands();
    assert_eq!(sorted(commands[3..commands.len() - 1].to_vec()), builds);
    assert_eq!(commands.last().unwrap(), PLAYWRIGHT);
}

mod execution_cost {
    use super::*;

    #[test]
    fn run_every_required_final_ci_check() {
        let f = Gates::new();
        f.put("README.md", "# Product\n");
        let retry = [
            ("BROCCOLI_FAILED_CHECKS", "Web checks"),
            ("BROCCOLI_REUSE", "Rust tests,Playwright"),
        ];
        let names = [
            "Markdown",
            "Artifacts",
            "Product profile",
            "Rust Clippy",
            "Rust format",
            "Rust tests",
            "Web checks",
            "Workflow rules",
        ];
        let ci_names = ["API build", "Dashboard build", "Playwright", "Web build"];
        let status = |rows: &[Value]| {
            rows.iter()
                .map(|row| {
                    (
                        row["name"].as_str().unwrap().to_owned(),
                        row["status"].as_str().unwrap().to_owned(),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        };
        let passed = |names: &[&str]| {
            names
                .iter()
                .map(|name| (name.to_string(), "passed".to_owned()))
                .collect::<BTreeMap<_, _>>()
        };
        f.run(&["product", "check"], &retry, 0);
        let rows = f.timings();
        assert_eq!(rows.len(), names.len());
        assert_eq!(status(&rows), passed(&names));
        f.run(&["product", "ci"], &retry, 0);
        let rows = f.timings();
        assert_eq!(rows.len(), names.len() + ci_names.len());
        assert_eq!(status(&rows[names.len()..]), passed(&ci_names));
        let mut failing = retry.to_vec();
        failing.push(("FAIL", "test"));
        f.run(&["product", "check"], &failing, 1);
        let mut expected = passed(&names);
        expected.insert("Rust tests".into(), "failed".into());
        assert_eq!(status(&f.timings()[rows.len()..]), expected);
    }
}

#[test]
fn formatting_retry_stops_before_expensive_checks() {
    let f = Gates::new();
    f.run(
        &["product", "check"],
        &[("BROCCOLI_FAILED_CHECKS", "Rust format"), ("FAIL", "fmt")],
        1,
    );
    assert_eq!(
        f.commands(),
        ["pnpm artifacts:validate", "cargo fmt --all -- --check"]
    );
}

#[test]
fn legacy_lead_receives_compatible_artifact_timing_labels() {
    let f = Gates::new();
    git(f.root.path(), &["init", "-q"]);
    f.put(
        "package.json",
        r#"{"version":"0.7.0","scripts":{"spec:validate":"exit 1"}}"#,
    );
    git(f.root.path(), &["add", "package.json"]);
    git(f.root.path(), &["commit", "-qm", "legacy"]);
    f.put(
        "package.json",
        r#"{"scripts":{"artifacts:validate":"node .agents/scripts/artifacts.mjs validate"}}"#,
    );
    for version in ["", "2"] {
        f.run(
            &["product", "focused", "docs"],
            &[("BROCCOLI_EVIDENCE_VERSION", version)],
            0,
        );
    }
    assert_eq!(
        f.commands()
            .into_iter()
            .filter(|name| name.contains("validate"))
            .collect::<Vec<_>>(),
        ["pnpm artifacts:validate", "pnpm artifacts:validate"]
    );
    assert_eq!(
        f.timings()
            .iter()
            .filter_map(|row| row["name"].as_str())
            .filter(|name| ["OpenSpec", "Artifacts"].contains(name))
            .collect::<Vec<_>>(),
        ["OpenSpec", "Artifacts"]
    );
}

#[test]
fn playwright_blocks_split_server_failures() {
    let f = Gates::new();
    for (line, reason, stdout) in [
        (
            r#"[WebServer] recovery {"failed":3,"token":"private"}"#,
            "recovery.*3",
            "1",
        ),
        (
            "[WebServer] thread 'main' panicked at src/main.rs:22",
            "panic",
            "",
        ),
        (
            "[WebServer] UnhandledPromiseRejection: private",
            "unhandled",
            "",
        ),
    ] {
        f.run(
            &["product", "focused", "browser"],
            &[("SERVER_LOG", line), ("SERVER_STDOUT", stdout)],
            1,
        );
        let rows = f.timings();
        let last = rows.last().unwrap();
        assert_eq!(last["status"], "failed");
        let diagnostic = last["diagnostic"].as_str().unwrap();
        output_matches(diagnostic, reason);
        assert!(!diagnostic.contains("private"));
        assert!(!diagnostic.contains("token"));
    }
    f.run(
        &["product", "focused", "browser"],
        &[(
            "SERVER_LOG",
            "[WebServer] recovery failed: 0\nTest title: panic and unhandled errors",
        )],
        0,
    );
}

#[test]
fn cheap_failure_prevents_focused_builds_and_browser_execution() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    executable(root, "pnpm", "#!/bin/sh\nexit 1\n");
    invoke(
        Command::new(crate::common::binary())
            .args(["check-runner", "product", "focused", "web", "browser"])
            .current_dir(root)
            .env_clear()
            .env("PATH", root)
            .env("BROCCOLI_CHECK_TIMINGS_FILE", root.join("timings")),
        1,
    );
    let names = read(root, "timings")
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line).unwrap()["name"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(sorted(names), ["Product profile", "Workflow rules"]);
}

const INVENTORY: &str = ".agents/managed.json";
const WORKFLOW: &str = ".agents/workflows/feature.yaml";
const RETIRED: &str = ".agents/scripts/retired.mjs";
const VERSION: &str = ".agents/VERSION";
const PREVIOUS: &str = "previous release\n";

fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

struct Upgrade {
    _root: TempDir,
    project: PathBuf,
    fresh: String,
    manifest: Value,
}

impl Upgrade {
    fn new() -> Self {
        let (root, project) = project();
        let fresh = read(&project, WORKFLOW);
        let mut manifest: Value = serde_json::from_str(&read(&project, INVENTORY)).unwrap();
        for file in [WORKFLOW, RETIRED] {
            put(&project, file, PREVIOUS);
            manifest["files"][file] = json!(digest(PREVIOUS));
        }
        let fixture = Self {
            _root: root,
            project,
            fresh,
            manifest,
        };
        fixture.save();
        fixture
    }

    fn put(&self, file: &str, data: &str) {
        put(&self.project, file, data);
    }

    fn read(&self, file: &str) -> String {
        read(&self.project, file)
    }

    fn save(&self) {
        self.put(INVENTORY, &self.manifest.to_string());
    }

    fn upgrade(&self, args: &[&str], status: i32) -> String {
        let mut arguments = vec!["generator", "upgrade", "."];
        arguments.extend_from_slice(args);
        run(&self.project, &arguments, status)
    }

    fn set_version(&mut self, version: &str) {
        let version_file = format!("{version}\n");
        self.manifest["version"] = json!(version);
        self.put(VERSION, &version_file);
        self.manifest["files"][VERSION] = json!(digest(&version_file));
        self.save();
    }
}

#[test]
fn upgrade_preserves_extensions_and_converges() {
    let f = Upgrade::new();
    let local = [
        ".broccoli/config.yaml",
        ".broccoli/skills/editor/SKILL.md",
        ".broccoli.local/config.yaml",
        "AGENTS.md",
        "README.md",
        "package.json",
        ".agents/custom.md",
    ];
    for file in local {
        f.put(file, "project content");
    }
    let original = f.read(INVENTORY);
    output_matches(&f.upgrade(&["--dry-run"], 0), "Preview.*changes");
    assert_eq!(f.read(INVENTORY), original);
    assert_eq!(f.read(WORKFLOW), PREVIOUS);
    assert!(
        f.upgrade(&[], 0)
            .contains("remove .agents/scripts/retired.mjs")
    );
    assert_eq!(f.read(WORKFLOW), f.fresh);
    assert!(!f.project.join(RETIRED).exists());
    for file in local {
        assert_eq!(f.read(file), "project content");
    }
    let manifest: Value = serde_json::from_str(&f.read(INVENTORY)).unwrap();
    let files = &manifest["files"];
    assert_eq!(files[WORKFLOW], digest(&f.fresh));
    assert!(files.get(RETIRED).is_none());
    assert!(files.get(".broccoli/config.yaml").is_none());
    assert!(f.upgrade(&[], 0).contains("0 changes"));
}

mod extension_layer {
    use super::*;

    #[test]
    fn reject_changed_core() {
        let f = Upgrade::new();
        let core = ".agents/scripts/workflow.mjs";
        f.put(core, "local edit");
        let original = f.read(INVENTORY);
        output_matches(
            &f.upgrade(&[], 1),
            r"(?s)Managed file conflicts.*workflow\.mjs",
        );
        for (file, expected) in [
            (core, "local edit"),
            (INVENTORY, original.as_str()),
            (WORKFLOW, PREVIOUS),
            (RETIRED, PREVIOUS),
        ] {
            assert_eq!(f.read(file), expected);
        }
    }
}

#[test]
fn upgrade_refuses_unsafe_inventory_links_and_busy_workspaces() {
    let mut f = Upgrade::new();
    for file in [
        "README.md",
        ".broccoli/config.yaml",
        ".agents/../AGENTS.md",
        INVENTORY,
    ] {
        f.manifest["files"][file] = json!(digest("local"));
        f.save();
        assert!(f.upgrade(&[], 1).contains("Invalid managed entry"));
        f.manifest["files"].as_object_mut().unwrap().remove(file);
    }
    f.save();
    f.put(".work/edit.yaml", "status: active");
    assert!(f.upgrade(&[], 1).contains("Unfinished workflow"));
    f.put(".work/edit.yaml", "status: done");
    fs::hard_link(f.project.join(WORKFLOW), f.project.join("copy")).unwrap();
    assert!(f.upgrade(&[], 1).contains("Unsafe file"));
    fs::remove_file(f.project.join("copy")).unwrap();
    fs::rename(f.project.join(".agents/workflows"), f.project.join("moved")).unwrap();
    symlink(f.project.join("moved"), f.project.join(".agents/workflows")).unwrap();
    assert!(f.upgrade(&[], 1).contains("Unsafe directory"));
}

#[test]
fn upgrade_requires_a_manifest_for_unrecognized_legacy_bytes() {
    let f = Upgrade::new();
    fs::remove_file(f.project.join(INVENTORY)).unwrap();
    f.put(VERSION, "0.1.0\n");
    assert!(f.upgrade(&[], 1).contains("Missing .agents/managed.json"));
    f.put(VERSION, "0.6.0\n");
    assert!(f.upgrade(&[], 1).contains("Managed file conflicts"));
    assert!(!f.project.join(INVENTORY).exists());
}

#[test]
fn promoting_a_lesson_preserves_the_core_inventory() {
    let f = Upgrade::new();
    f.upgrade(&[], 0);
    f.put("docs/results.md", "Verified coverage");
    run(
        &f.project,
        &[
            "feedback",
            "promote",
            "api",
            "skill",
            "Validate timing before delivery.",
            "--reviewed",
            "docs/results.md#L1",
        ],
        0,
    );
    assert!(
        f.read(".broccoli/knowledge/project.md")
            .contains("Validate timing")
    );
    assert!(f.upgrade(&["--dry-run"], 0).contains("0 changes"));
}

mod release_0_10_0 {
    use super::*;

    #[test]
    fn preserve_workflow_resume() {
        let mut f = Upgrade::new();
        f.set_version("0.9.5");
        let original = f.read(INVENTORY);
        assert!(
            f.upgrade(&["--resume-workflows"], 1)
                .contains("--resume-workflows requires a 0.9.0 to 0.10.0 workflow upgrade")
        );
        assert_eq!(f.read(VERSION), "0.9.5\n");
        assert_eq!(f.read(INVENTORY), original);
        assert!(!f.project.join(".work/legacy-acceptance.json").exists());

        f.set_version("0.9.0");
        let task = ".work/continued.yaml";
        let checkpoint = "version: 1\nchange: continued\nstatus: blocked\nhistory: []\ngraph: &shared {nodes: 4}\nartifacts: {graph: *shared}\n";
        let snapshot = ".work/legacy-acceptance.json";
        f.put(task, checkpoint);
        assert!(f.upgrade(&[], 1).contains("Unfinished workflow"));
        f.put(".work/continued.writer", "busy");
        assert!(
            f.upgrade(&["--resume-workflows"], 1)
                .contains("Busy workflow")
        );
        fs::remove_file(f.project.join(".work/continued.writer")).unwrap();
        let original = f.read(INVENTORY);
        output_matches(
            &f.upgrade(&["--dry-run", "--resume-workflows"], 0),
            r"(?s)Preview.*legacy-acceptance\.json",
        );
        assert!(!f.project.join(snapshot).exists());
        assert_eq!(f.read(VERSION), "0.9.0\n");
        assert_eq!(f.read(INVENTORY), original);
        assert_eq!(f.read(task), checkpoint);
        assert!(
            f.upgrade(&["--resume-workflows"], 0)
                .contains("Upgrade 0.9.0 → 0.10.0")
        );
        assert_eq!(f.read(task), checkpoint);
        let snapshot: Value = serde_json::from_str(&f.read(snapshot)).unwrap();
        let entries = snapshot["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["id"], "continued");
        assert_eq!(entries[0]["status"], "blocked");
        assert!(f.upgrade(&["--dry-run"], 0).contains("0 changes"));
    }
}
