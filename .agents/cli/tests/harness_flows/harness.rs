use crate::common::{git, project, put, read, repo, run, state};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

const LOG: &str = ".work/feedback.jsonl";
const REPORT: &str = ".work/reports/demo/report.md";
const CHECKPOINT: &str = ".work/demo.yaml";

struct Harness {
    _dir: TempDir,
    root: PathBuf,
}

impl Harness {
    fn new() -> Self {
        let (_dir, root) = project();
        Self { _dir, root }
    }
    fn invoke(&self, command: &str, args: &[&str], status: i32) -> String {
        let mut full = vec![command];
        full.extend_from_slice(args);
        run(&self.root, &full, status)
    }
    fn workflow(&self, args: &[&str]) -> String {
        self.invoke("workflow", args, 0)
    }
    fn reject(&self, args: &[&str]) -> String {
        self.invoke("workflow", args, 1)
    }
    fn feedback(&self, args: &[&str], status: i32) -> String {
        self.invoke("feedback", args, status)
    }
    fn state(&self) -> Value {
        state(&self.root, "demo")
    }
    fn read(&self, file: &str) -> String {
        read(&self.root, file)
    }
    fn put(&self, file: &str, body: &str) {
        put(&self.root, file, body);
    }
    fn check_script(&self, body: &str) {
        self.put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        self.put(
            "package.json",
            r#"{"private":true,"scripts":{"check:ci":"sh fixture-ci.sh"}}"#,
        );
        self.put("fixture-ci.sh", body);
    }
    fn records(&self) -> Vec<Value> {
        self.read(LOG)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

fn matches(text: &str, pattern: &str) {
    assert!(
        Regex::new(pattern).unwrap().is_match(text),
        "{pattern}: {text}"
    );
}

fn not_matches(text: &str, pattern: &str) {
    assert!(
        !Regex::new(pattern).unwrap().is_match(text),
        "{pattern}: {text}"
    );
}

#[test]
fn invalid_inputs_and_existing_destinations_are_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path();
    put(cwd, "bad.yaml", "product: a\nproduct: b\n");
    run(
        cwd,
        &[
            "generator",
            "create",
            "--config",
            "bad.yaml",
            "--out",
            "new",
        ],
        1,
    );
    assert!(!cwd.join("new").exists());
    run(cwd, &["generator", "create", "../escape"], 1);
    run(cwd, &["generator", "create", "demo", "--out", "."], 1);
    let names: Vec<_> = fs::read_dir(cwd)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["bad.yaml"]);
}

fn check_links(root: &Path, file: &str) {
    let path = root.join(file);
    let code = Regex::new(r"(?s)```.*?```|`[^`\n]+`").unwrap();
    let link = Regex::new(r#"(?:\]\(|\bsrc(?:set)?=")([^")]+)"#).unwrap();
    let heading = Regex::new(r"(?m)^#{1,6} (.+)$").unwrap();
    let slug = Regex::new(r"[^\w -]").unwrap();
    let content = read(root, file);
    for capture in link.captures_iter(&code.replace_all(&content, "")) {
        let link = &capture[1];
        if link.starts_with("https:") || link.starts_with("http:") {
            continue;
        }
        let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
        let target = if file.is_empty() {
            path.clone()
        } else {
            path.parent().unwrap().join(file)
        };
        assert!(target.exists(), "{} → {link}", path.display());
        if !anchor.is_empty() && target.extension().is_some_and(|ext| ext == "md") {
            let document = fs::read_to_string(target).unwrap();
            assert!(
                heading.captures_iter(&document).any(|m| {
                    slug.replace_all(&m[1].to_lowercase(), "").replace(' ', "-") == anchor
                }),
                "{} → {link}",
                path.display()
            );
        }
    }
}

#[test]
fn app_agent_guidance_is_generated_independently_of_activation() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path();
    put(
        cwd,
        "agent.yaml",
        "product: reading-list\nai: { enabled: true, agents: true }\n",
    );
    let full_config = repo().join("examples/reading-list.yaml");
    for (dir, input) in [
        ("plain", vec!["reading-list"]),
        ("agent", vec!["--config", "agent.yaml"]),
        ("full", vec!["--config", full_config.to_str().unwrap()]),
    ] {
        let mut args = vec!["generator", "create"];
        args.extend(input);
        args.extend(["--out", dir]);
        run(cwd, &args, 0);
        let root = cwd.join(dir);
        for guide in ["docs/product-agents.md", "docs/product-agent-experience.md"] {
            assert_eq!(read(&root, guide), read(repo(), guide));
            check_links(&root, guide);
        }
        let skill = ".agents/skills/broccoli-ai/SKILL.md";
        let instructions = read(&root, skill);
        assert_eq!(instructions, read(repo(), skill));
        assert!(instructions.contains("product-agents.md#evidence-for-a-task)"));
        for file in ["docs/project-profile.md", skill] {
            matches(
                &read(&root, file),
                r"\]\((?:\.\./)*(?:docs/)?product-agents\.md[#)]",
            );
            check_links(&root, file);
        }
        if dir != "plain" {
            for file in [
                "openapi.json",
                "Cargo.lock",
                "pnpm-lock.yaml",
                "apps/backend/Cargo.toml",
                "apps/web/package.json",
            ] {
                assert_eq!(read(&root, file), read(&cwd.join("plain"), file), "{file}");
            }
        }
    }
}

fn browser_rule(document: &str) -> &str {
    document
        .split_once("## Agent browser\n")
        .unwrap()
        .1
        .split("\n## ")
        .next()
        .unwrap()
}

#[test]
fn generated_browser_rules_preserve_chromium_isolation_and_chrome_opt_in() {
    let f = Harness::new();
    let original = read(repo(), "AGENTS.md");
    let rules = browser_rule(&original);
    assert!(rules.contains("headless Chromium"));
    assert!(rules.contains("user's Chrome only on explicit request for the current task"));
    assert_eq!(browser_rule(&f.read("AGENTS.md")), rules);
    assert_eq!(f.read("CLAUDE.md").trim(), "@AGENTS.md");
    let context = f.read(".agents/CONTEXT.md");
    assert!(context.contains("## Agent browser"));
    assert!(context.contains("--headed"));
    assert!(f.root.join("e2e/browser-isolation.spec.ts").exists());
}

#[test]
fn research_completes_and_resumes_at_the_relevant_stage() {
    let f = Harness::new();
    f.reject(&["start", "../bad", "feature", "goal"]);
    f.workflow(&["start", "demo", "research", "question"]);
    f.reject(&["start", "demo", "feature", "duplicate"]);
    f.reject(&["back", "demo", "findings", "skip"]);
    for stage in ["discovery", "collect", "compare", "findings"] {
        assert_eq!(f.state()["stage"], stage);
        f.workflow(&["pass", "demo", &format!("observed {stage}")]);
    }
    assert_eq!(f.state()["status"], "done");
    f.workflow(&["back", "demo", "collect", "source changed"]);
    assert_eq!(f.state()["stage"], "collect");
    assert_eq!(f.state()["status"], "active");
}

#[test]
fn failure_and_revision_changes_block_delivery_until_verified_again() {
    let f = Harness::new();
    git(&f.root, &["init", "-q"]);
    f.check_script("printf '%s\n' 'fixture-private-output'\nexit 1\n");
    f.workflow(&["start", "demo", "bugfix", "fix"]);
    f.workflow(&["block", "demo", "missing data"]);
    f.reject(&["pass", "demo", "skip"]);
    f.workflow(&["resume", "demo", "fixture available"]);
    for stage in ["diagnose", "design", "implement"] {
        assert_eq!(f.state()["stage"], stage);
        f.workflow(&["pass", "demo", &format!("evidence for {stage}")]);
    }
    f.reject(&["pass", "demo", "skip checks"]);
    f.reject(&["verify", "demo", "fixture-private-note"]);
    assert_eq!(f.state()["status"], "blocked");
    assert_eq!(f.state()["stage"], "verify");
    f.reject(&["verify", "demo", "still blocked"]);
    f.check_script("printf '%s\n' changed > changed-by-check.txt\n");
    f.workflow(&["resume", "demo", "retry with a changing check"]);
    f.reject(&["verify", "demo", "candidate changed"]);
    assert_eq!(f.state()["status"], "blocked");
    f.check_script("exit 0\n");
    f.workflow(&["resume", "demo", "repaired"]);
    f.workflow(&["verify", "demo", "retry"]);
    assert_eq!(f.state()["stage"], "deliver");
    f.put("README.md", "new change");
    f.reject(&["pass", "demo", "stale candidate"]);
    f.workflow(&["back", "demo", "verify", "recheck"]);
    f.workflow(&["verify", "demo", "updated"]);
    f.workflow(&["pass", "demo", "report"]);
    let state = f.state();
    assert_eq!(state["status"], "done");
    assert_eq!(
        state["history"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|event| event["action"] == "verify")
            .count(),
        4
    );
    let records = f.records();
    assert_eq!(
        records
            .iter()
            .map(|row| row["pattern"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "workflow.block",
            "workflow.resume",
            "verify.failed",
            "workflow.resume",
            "verify.changed",
            "workflow.resume",
            "verify.passed",
            "workflow.back",
            "verify.passed",
            "workflow.done",
        ]
    );
    let version = f.read(".agents/VERSION");
    for row in records {
        assert_eq!(row["task"], "demo");
        assert_eq!(row["version"], version.trim());
        assert!(row["stage"].as_str().is_some_and(|s| !s.is_empty()));
    }
    not_matches(&f.read(LOG), "fixture-private|still blocked");
}

#[test]
fn feedback_groups_distinct_tasks_without_rewriting_the_log() {
    let f = Harness::new();
    for command in ["report", "review"] {
        f.feedback(&[command], 0);
    }
    assert!(!f.root.join(LOG).exists());
    f.feedback(
        &[
            "add",
            "missing",
            "correction",
            "setup.discover",
            "Mention the setup command.",
        ],
        1,
    );
    assert!(!f.root.join(LOG).exists());
    for task in ["demo", "another"] {
        f.workflow(&["start", task, "research", "compare"]);
    }
    f.feedback(
        &[
            "add",
            "demo",
            "unknown",
            "setup.discover",
            "Mention the setup command.",
        ],
        1,
    );
    f.feedback(
        &["add", "demo", "correction", "setup.discover", "Two\nlines"],
        1,
    );
    for (task, note) in [
        ("demo", "Mention the setup command."),
        ("demo", "Show setup before verify."),
        ("another", "Mention the setup command."),
    ] {
        f.feedback(&["add", task, "correction", "setup.discover", note], 0);
    }
    for step in ["plan", "write", "verify", "deliver"] {
        f.feedback(
            &[
                "add",
                "demo",
                "correction",
                "notes.one-task",
                &format!("Clarify the {step} step."),
            ],
            0,
        );
    }
    let notes = f.records();
    assert_eq!(notes.len(), 7);
    assert!(notes.iter().all(|row| row["category"] == "correction"));
    let mut synthetic = notes[0].clone();
    synthetic["source"] = json!("synthetic");
    synthetic["pattern"] = json!("trial.control");
    let mut log = OpenOptions::new()
        .append(true)
        .open(f.root.join(LOG))
        .unwrap();
    writeln!(log, "{}\n{synthetic}\nfixture-private-malformed", notes[0]).unwrap();
    let before = f.read(LOG);
    for command in ["report", "review"] {
        let output = f.feedback(&[command], 0);
        let group = output
            .lines()
            .find(|line| line.contains("setup.discover"))
            .unwrap();
        matches(
            group,
            r"(?i)3 (?:occurrences?|events?|records?|observations?)\b",
        );
        matches(group, r"(?i)2 (?:distinct |affected )?tasks?\b");
        matches(&output, "(?i)malformed|invalid|skipped");
        not_matches(&output, r"fixture-private-malformed|trial\.control");
        if command == "review"
            && let Some(other) = output.find("notes.one-task")
        {
            assert!(output.find("setup.discover").unwrap() < other);
        }
    }
    assert_eq!(f.read(LOG), before);
}

#[test]
fn feedback_storage_failure_keeps_workflow_status_and_link_target() {
    let f = Harness::new();
    f.put("private.txt", "fixture-private-target");
    f.workflow(&["start", "demo", "research", "fixture"]);
    symlink(f.root.join("private.txt"), f.root.join(LOG)).unwrap();
    let halted = f.workflow(&["block", "demo", "missing data"]);
    assert_eq!(f.state()["status"], "blocked");
    matches(&halted, "(?i)feedback");
    f.feedback(
        &["add", "demo", "correction", "setup.discover", "Use setup."],
        1,
    );
    assert!(
        !f.feedback(&["report"], 1)
            .contains("fixture-private-target")
    );
    assert_eq!(f.read("private.txt"), "fixture-private-target");
}

#[test]
fn interrupted_feedback_append_leaves_later_records_readable() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "research", "fixture"]);
    f.put(LOG, r#"{"task":"unfinished"#);
    f.workflow(&["block", "demo", "missing data"]);
    let report = f.feedback(&["review"], 0);
    assert!(report.contains("workflow.block"));
    assert!(report.contains("Skipped invalid feedback records: 1"));
}

#[test]
fn features_capture_requirements_and_improvements_capture_baselines() {
    for (route, expected) in [("feature", "requirements"), ("improvement", "baseline")] {
        let f = Harness::new();
        f.workflow(&["start", "demo", route, "user journey"]);
        f.reject(&["pass", "demo", ""]);
        f.workflow(&["pass", "demo", "discovery findings"]);
        let state = f.state();
        assert_eq!(state["stage"], expected);
        assert!(
            f.workflow(&["status", "demo"])
                .contains(state["next"].as_str().unwrap())
        );
        f.workflow(&["pass", "demo", "recorded"]);
        assert_eq!(f.state()["stage"], "design");
    }
}

#[test]
fn auto_recommends_substantive_delegation() {
    let f = Harness::new();
    f.reject(&["start", "demo", "feature", "goal", "--size", "huge"]);
    f.reject(&[
        "start", "demo", "feature", "goal", "--mode", "solo", "--size", "large",
    ]);
    matches(
        &f.workflow(&["start", "demo", "feature", "goal"]),
        "auto · medium.*delegate a substantive task",
    );
    assert!(
        f.workflow(&["pass", "demo", "scope"])
            .contains("delegate to broccoli_analyst")
    );
    assert!(
        f.workflow(&["start", "wide", "feature", "goal", "--size", "large"])
            .contains("independent verification")
    );
    f.workflow(&["work", "wide", "lead", "analyst", "local"]);
    f.workflow(&["finish", "wide", "lead", "done"]);
    assert!(
        f.workflow(&["status", "wide"])
            .contains("0/2 specialist results")
    );
    f.workflow(&["work", "wide", "specialist", "analyst", "independent"]);
    f.workflow(&["finish", "wide", "specialist", "done"]);
    assert!(
        f.workflow(&["status", "wide"])
            .contains("1/2 specialist results")
    );
    assert!(
        f.workflow(&["start", "tiny", "feature", "goal", "--size", "small"])
            .contains("lead handles focused work")
    );
}

#[test]
fn auto_keeps_concurrent_and_legacy_assignments_while_solo_limits_ownership() {
    let f = Harness::new();
    f.reject(&["start", "demo", "feature", "goal", "--mode", "other"]);
    f.workflow(&["start", "demo", "feature", "goal"]);
    let mut legacy = f.state();
    assert_eq!(legacy["mode"], "auto");
    legacy.as_object_mut().unwrap().remove("mode");
    f.put(CHECKPOINT, &legacy.to_string());
    f.workflow(&["work", "demo", "lead", "lead", "scope"]);
    f.workflow(&["work", "demo", "one", "analyst", "check A"]);
    f.workflow(&["work", "demo", "two", "reviewer", "check B"]);
    f.reject(&["work", "demo", "two", "qa", "wrong role"]);
    f.workflow(&["finish", "demo", "two", "ok"]);
    f.reject(&["pass", "demo", "one still running"]);
    f.workflow(&["cancel", "demo", "one", "no longer needed"]);
    f.reject(&["pass", "demo", "lead still working"]);
    f.workflow(&["finish", "demo", "lead", "done"]);
    f.workflow(&["pass", "demo", "reviewed"]);
    assert_eq!(f.state()["mode"], "auto");
    f.reject(&["finish", "demo", "one", "late result"]);
    f.workflow(&["start", "single", "research", "question", "--mode", "solo"]);
    f.reject(&["work", "single", "one", "analyst", "forbidden"]);
    assert!(
        f.workflow(&["work", "single", "lead", "analyst", "research"])
            .contains("open lead assignment")
    );
    f.reject(&["pass", "single", "lead still working"]);
    f.workflow(&["finish", "single", "lead", "done"]);
    f.workflow(&["pass", "single", "scope"]);
}

#[test]
fn team_requires_fresh_specialist_evidence_on_every_visit() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "feature", "goal", "--mode", "team"]);
    f.workflow(&["pass", "demo", "scope"]);
    f.reject(&["pass", "demo", "missing worker"]);
    f.workflow(&["work", "demo", "lead", "analyst", "prepare"]);
    f.workflow(&["finish", "demo", "lead", "only lead"]);
    f.reject(&["pass", "demo", "missing worker"]);
    f.workflow(&["work", "demo", "worker", "analyst", "requirements"]);
    f.workflow(&["finish", "demo", "worker", "scenarios"]);
    f.workflow(&["pass", "demo", "ready"]);
    f.workflow(&["back", "demo", "requirements", "scope changed"]);
    f.reject(&["pass", "demo", "stale evidence"]);
    f.workflow(&["block", "demo", "no workers"]);
    f.reject(&["work", "demo", "b", "analyst", "while blocked"]);
    f.workflow(&["resume", "demo", "available"]);
    f.workflow(&["work", "demo", "b", "analyst", "scope"]);
    f.workflow(&["cancel", "demo", "b", "interrupted"]);
    f.reject(&["pass", "demo", "cancelled"]);
}

#[test]
fn report_displays_outcomes_and_escapes_checkpoint_prose() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "research", "Compare options"]);
    f.workflow(&["work", "demo", "lead", "analyst", "Inspect sources"]);
    f.workflow(&[
        "finish",
        "demo",
        "lead",
        "Compared A and B. ![hidden](https://example.org/a)\n# injected",
    ]);
    let before = f.state();
    assert!(f.workflow(&["report", "demo"]).contains(REPORT));
    let report = f.read(REPORT);
    matches(&report, "lead.*analyst.*Compared A and B");
    not_matches(&report, r"!\[hidden\]|\n# injected");
    assert!(report.contains("No verification"));
    assert_eq!(f.state(), before);
    f.reject(&["report", "../demo"]);
    f.reject(&["report", "demo", "extra"]);
    for stage in ["discovery", "collect", "compare", "findings"] {
        f.workflow(&["pass", "demo", &format!("Completed {stage}")]);
    }
    assert!(f.read(REPORT).contains("Completed findings"));
    f.workflow(&["back", "demo", "collect", "More sources"]);
    matches(&f.read(REPORT), "active.*research.*collect");
}

#[test]
fn verification_report_preserves_failed_attempts_across_retry() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "bugfix", "Verify retry"]);
    for stage in ["diagnose", "design", "implement"] {
        f.workflow(&["pass", "demo", stage]);
    }
    f.check_script(r#"printf '%s' '{"action":"Open app","expected":"Ready","observed":"First screen"}' > "$BROCCOLI_EVIDENCE_DIR/01-start.json"
printf '%s' 'image' > "$BROCCOLI_EVIDENCE_DIR/01-start.png"
printf '%s' '{}' > "$BROCCOLI_EVIDENCE_DIR/02-missing.json"
printf '%s\n' 'private-output'
exit 1
"#);
    f.reject(&["verify", "demo", "First attempt"]);
    let first = f.read(REPORT);
    for detail in ["Blocked", "First screen", "unavailable"] {
        assert!(first.contains(detail), "{first}");
    }
    assert!(!first.contains("private-output"));
    let screenshot = Regex::new(r"!\[.*?\]\(([^)]+\.png)\)").unwrap();
    let image = f
        .root
        .join(Path::new(REPORT).parent().unwrap())
        .join(&screenshot.captures(&first).unwrap()[1]);
    assert!(image.exists());
    f.check_script("exit 0\n");
    f.workflow(&["resume", "demo", "Fixed"]);
    f.workflow(&["verify", "demo", "Retried"]);
    f.workflow(&["pass", "demo", "Handed off"]);
    assert_eq!(f.state()["status"], "done");
    let report = f.read(REPORT);
    for detail in ["Passed", "No screenshots", "Handed off"] {
        assert!(report.contains(detail), "{report}");
    }
    assert_eq!(report.matches("First screen").count(), 1);
    fs::remove_file(image).unwrap();
    f.workflow(&["report", "demo"]);
    assert!(!f.read(REPORT).contains("!["));
}

#[test]
fn report_storage_rejects_directory_links_and_recovers() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "research", "Sources"]);
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), f.root.join(".work/reports")).unwrap();
    f.reject(&["report", "demo"]);
    for stage in ["discovery", "collect", "compare"] {
        f.workflow(&["pass", "demo", stage]);
    }
    assert!(
        f.reject(&["pass", "demo", "findings"])
            .contains("Unsafe directory")
    );
    assert_eq!(f.state()["stage"], "findings");
    fs::remove_file(f.root.join(".work/reports")).unwrap();
    f.workflow(&["pass", "demo", "findings"]);
    assert_eq!(f.state()["status"], "done");
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

fn ui_documents(f: &Harness) {
    f.put(
        "changes/demo/proposal.md",
        "## Goal\nUsable form\n## Why\nMissing labels\n## Approach\nVisible labels",
    );
    f.put(
        "changes/demo/design.md",
        "[Proposal](proposal.md)\nUse native controls.",
    );
    f.put(
        "changes/demo/ux.md",
        "[Proposal](proposal.md) [Design](design.md)\nKeyboard focus.",
    );
}

#[test]
fn tool_and_product_ui_changes_require_design_even_if_scope_was_omitted() {
    let design = crate::common::ui_design();
    for file in [
        ".agents/dashboard/src/dashboard.jsx",
        "apps/web/src/style.css",
    ] {
        let f = Harness::new();
        f.workflow(&["start", "demo", "bugfix", "fix"]);
        f.workflow(&["pass", "demo", "diagnosed"]);
        f.workflow(&["pass", "demo", "initial plan"]);
        f.put(file, "changed");
        assert!(
            f.reject(&["pass", "demo", "skip"])
                .contains("back demo design")
        );
        f.workflow(&["back", "demo", "design", "UI changed"]);
        ui_documents(&f);
        f.workflow(&["pass", "demo", "updated", "--ds", &design]);
        assert!(
            f.state()["scope"]
                .as_array()
                .unwrap()
                .contains(&json!("ui"))
        );
        f.workflow(&["pass", "demo", "implemented"]);
    }
}

#[test]
fn ui_research_routes_design_skill_and_requires_reference_at_findings() {
    let f = Harness::new();
    f.workflow(&["start", "demo", "research", "controls", "--scope", "ui"]);
    for stage in ["discovery", "collect", "compare"] {
        assert!(
            f.workflow(&["pass", "demo", stage])
                .contains("broccoli-tailwind-design-system")
        );
    }
    assert!(f.reject(&["pass", "demo", "findings"]).contains("--ds"));
    f.workflow(&[
        "pass",
        "demo",
        "findings",
        "--ds",
        &crate::common::ui_design(),
    ]);
    assert_eq!(f.state()["status"], "done");
}

mod solo_overhead {
    use super::*;

    #[test]
    fn higher_risk_retains_planning() {
        let f = Harness::new();
        let small = ["--mode", "solo", "--size", "small"];
        for scope in ["ui", "api", "mcp", "ai"] {
            let mut args = vec!["start", scope, "feature", "Scoped"];
            args.extend(small);
            args.extend(["--scope", scope]);
            assert!(f.workflow(&args).contains("active discovery"));
        }
        let start = |id, route, goal, flags: &[&str]| {
            let mut args = vec!["start", id, route, goal];
            args.extend(small);
            args.extend(flags);
            f.workflow(&args)
        };
        assert!(
            start("explicit", "bugfix", "Fix", &["--roles", "explorer"])
                .contains("active diagnose")
        );
        assert!(
            f.reject(&["pass", "explicit", "No analysis"])
                .contains("Missing result from explorer")
        );
        assert!(start("study", "research", "Research", &[]).contains("active discovery"));
        assert!(start("demo", "bugfix", "Fix", &[]).contains("active implement"));
        f.put("new.jsx", "export const View = () => null;");
        assert!(
            f.reject(&["pass", "demo", "UI now needed"])
                .contains("Revisit design")
        );
        f.workflow(&["back", "demo", "design", "Scope grew"]);
        assert_eq!(f.state()["stage"], "design");
        assert!(f.reject(&["pass", "demo", "No evidence"]).contains("--ds"));
        ui_documents(&f);
        f.workflow(&[
            "pass",
            "demo",
            "Layout",
            "--ds",
            &crate::common::ui_design(),
        ]);
        let state = f.state();
        assert_eq!(state["stage"], "implement");
        assert!(state.get("size").is_none());
        let file = ".agents/workflows/feature.yaml";
        f.put(
            file,
            &f.read(file)
                .replace("  - design", "  - compare\n  - design"),
        );
        assert!(start("custom", "feature", "Local step", &[]).contains("active discovery"));
    }
}
