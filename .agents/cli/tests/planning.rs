use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

fn checkout() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

fn run(cwd: &Path, args: &[&str], expected_status: i32) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_broccoli"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run native Broccoli CLI");
    let stdout = String::from_utf8(result.stdout).unwrap();
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert_eq!(
        result.status.code(),
        Some(expected_status),
        "{args:?}\n{stdout}{stderr}"
    );
    if expected_status == 0 { stdout } else { stderr }
}

fn json_output(cwd: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&run(cwd, args, 0)).expect("native CLI JSON")
}

fn put(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn project() -> TempDir {
    let fixture = tempdir().unwrap();
    run(fixture.path(), &["generator", "create", "product"], 0);
    fixture
}

struct Promotion {
    _fixture: TempDir,
    root: std::path::PathBuf,
}

impl Promotion {
    fn new() -> Self {
        let fixture = project();
        let root = fixture.path().join("product");
        put(&root, "docs/operations.md", "# Operations\n");
        put(
            &root,
            "docs/results.md",
            "Retry reproduced the invoice error.",
        );
        Self {
            _fixture: fixture,
            root,
        }
    }

    fn promote(&self, args: &[&str], status: i32) -> String {
        run(
            &self.root,
            &[&["feedback", "promote", "api"][..], args].concat(),
            status,
        )
    }
}

const LESSON: &str = "Check invoice retries before delivery.";
const REVIEWED: &[&str] = &["--reviewed", "docs/results.md#L1"];

#[test]
fn planner_cli_renders_a_compact_solo_route() {
    let result = json_output(checkout(), &["plan", "Fix a typo in README"]);
    assert_eq!(result["stages"], json!(["implement", "verify", "deliver"]));
}

mod adaptive_delivery {
    use super::*;

    #[test]
    fn confirmed_learning_is_promoted_with_evidence_and_retrieved_in_scope() {
        let fixture = Promotion::new();
        put(
            &fixture.root,
            ".agents/skills/broccoli-verify/SKILL.md",
            "# Verify",
        );
        put(&fixture.root, "docs/architecture.md", "# Architecture");
        for destination in ["guide", "skill", "reference"] {
            let text = format!("{LESSON} Check {destination}.");
            let args = [&[destination, text.as_str()][..], REVIEWED].concat();
            fixture.promote(&args, 0);
            fixture.promote(&args, 1);
            let result = json_output(&fixture.root, &["plan", "Invoice API"]);
            let excerpt = result["sources"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|source| source["excerpt"].as_str())
                .find(|excerpt| excerpt.contains(&text))
                .unwrap_or_else(|| panic!("Missing {destination} guidance: {result}"));
            assert!(
                excerpt
                    .split_once("api")
                    .is_some_and(|(_, after)| after.contains("docs/results.md#L1")),
                "{excerpt}"
            );
        }
    }

    #[test]
    fn private_or_unconfirmed_learning_is_excluded_from_promotion_and_retrieval() {
        let fixture = Promotion::new();
        put(
            &fixture.root,
            ".work/feedback.jsonl",
            &("{}\n".repeat(90_000) + &json!({"proposal":LESSON}).to_string()),
        );
        fixture.promote(&[&["guide", LESSON][..], REVIEWED].concat(), 1);
        let safe = "Check retries before delivery.";
        fixture.promote(&["guide", safe], 1);
        fixture.promote(&["guide", safe, "--reviewed", ".work/feedback.jsonl#L1"], 1);
        fixture.promote(
            &[&["guide", "Check secret with token."][..], REVIEWED].concat(),
            1,
        );
        fixture.promote(&[&["../guide", LESSON][..], REVIEWED].concat(), 1);
        fixture.promote(&[&["guide", safe][..], REVIEWED].concat(), 0);
        let result = json_output(
            &fixture.root,
            &["plan", "Web retries", "--files", "docs/operations.md"],
        );
        assert!(!result.to_string().contains("Check retries"));
    }
}

#[cfg(unix)]
#[test]
fn promotion_refuses_redirected_and_multiply_linked_guidance() {
    let fixture = Promotion::new();
    let file = fixture.root.join("docs/operations.md");
    let original = fixture.root.join("docs/results.md");
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&original, &file).unwrap();
    fixture.promote(&[&["guide", LESSON][..], REVIEWED].concat(), 1);
    fs::remove_file(&file).unwrap();
    fs::hard_link(&original, &file).unwrap();
    fixture.promote(&[&["guide", LESSON][..], REVIEWED].concat(), 1);
}

#[test]
fn generated_planner_checks_scoped_unicode_guidance_against_current_test_evidence() {
    let fixture = tempdir().unwrap();
    let root = fixture.path().join("pilot");
    run(
        checkout(),
        &[
            "generator",
            "create",
            "--config",
            "examples/reading-list.yaml",
            "--out",
            root.to_str().unwrap(),
        ],
        0,
    );
    let lesson = "\u{041f}\u{0440}\u{043e}\u{0432}\u{0435}\u{0440}\u{044f}\u{0439}\u{0442}\u{0435} \u{043d}\u{0430}\u{0437}\u{0432}\u{0430}\u{043d}\u{0438}\u{0435} \u{043f}\u{0440}\u{043e}\u{0434}\u{0443}\u{043a}\u{0442}\u{0430} \u{0438} \u{0443}\u{0441}\u{043f}\u{0435}\u{0448}\u{043d}\u{044b}\u{0439} \u{043e}\u{0442}\u{0432}\u{0435}\u{0442}.";
    let source = "apps/web/src/health.test.ts";
    run(
        &root,
        &[
            "feedback",
            "promote",
            "web",
            "guide",
            lesson,
            "--reviewed",
            &format!("{source}#L6"),
        ],
        0,
    );
    let preview = || run(&root, &["plan", "Fix web response"], 0);
    assert!(preview().contains(lesson));
    fs::remove_file(root.join(source)).unwrap();
    assert!(!preview().contains(lesson));
}

#[test]
fn task_promotions_check_both_journals_and_fail_closed_on_stale_registration() {
    let fixture = tempdir().unwrap();
    let origin = fs::canonicalize(fixture.path()).unwrap();
    let root = origin.join(".work/trees/sample");
    let admin = ".git/worktrees/sample";
    let token = "4fec8c2b-81c0-4a5e-b92b-1b20c35c2bef";
    put(
        &origin,
        ".work/sample.yaml",
        &json!({"change":"sample","worktree":{"token":token,"attempt":1}}).to_string(),
    );
    put(
        &root,
        ".git",
        &format!("gitdir: {}", origin.join(admin).display()),
    );
    put(
        &origin,
        &format!("{admin}/gitdir"),
        root.join(".git").to_str().unwrap(),
    );
    put(
        &origin,
        &format!("{admin}/HEAD"),
        "ref: refs/heads/codex/sample",
    );
    put(&origin, &format!("{admin}/broccoli-task"), token);
    put(&root, "docs/results.md", "Check passed.");
    put(&root, "docs/operations.md", "# Guide");
    let original = "Keep this initial observation local.";
    let local = "Keep this second observation local.";
    put(
        &origin,
        ".work/feedback.jsonl",
        &json!({"proposal":original}).to_string(),
    );
    put(
        &root,
        ".work/feedback.jsonl",
        &json!({"proposal":local}).to_string(),
    );
    let promote = |lesson, status| {
        run(
            &root,
            &[
                "feedback",
                "promote",
                "api",
                "guide",
                lesson,
                "--reviewed",
                "docs/results.md#L1",
            ],
            status,
        )
    };
    for lesson in [original, local] {
        assert!(promote(lesson, 1).contains("Rewrite private feedback"));
    }
    promote("Check retries after a timeout.", 0);
    put(&origin, &format!("{admin}/broccoli-task"), "mismatch");
    assert!(promote("Check for stale registrations.", 1).contains("registration"));
}

mod diagnosis_design_cost {
    use super::*;

    #[test]
    fn planning_model_affects_only_diagnosis_and_design() {
        let fixture = project();
        let root = fixture.path().join("product");
        let sol = "gpt-6.2-sol";
        let astra = "gpt-6.3-astra";
        let goal = "Fix repeated export ordering";
        let available = ["--models", "gpt-6.3-astra,gpt-6.2-sol"];
        let model = ["--model", astra, "--effort", "low"];
        let scoped = ["--planning-model", sol];
        let team = ["--mode", "team"];
        let solo = ["--mode", "solo"];
        let preview = |args: &[&str]| json_output(&root, &[&["plan", goal][..], args].concat());
        let workflow =
            |args: &[&str], status| run(&root, &[&["workflow"][..], args].concat(), status);
        let handoff = |id| json_output(&root, &["workflow", "handoff", id]);

        let mut defaults = preview(&[&team[..], &model, &available].concat());
        let mut result = preview(&[&team[..], &model, &available, &scoped].concat());
        let plans = result
            .as_object_mut()
            .unwrap()
            .remove("planningModel")
            .unwrap();
        assert_eq!(plans, json!({"diagnose":sol,"design":sol}));
        let agents = result.as_object_mut().unwrap().remove("agents").unwrap();
        let mut expected = defaults.as_object_mut().unwrap().remove("agents").unwrap();
        assert_eq!(result, defaults);
        for agent in expected.as_array_mut().unwrap() {
            if agent["role"] != "lead" && plans.get(agent["stage"].as_str().unwrap()).is_some() {
                agent["model"] = json!(sol);
            }
        }
        assert_eq!(agents, expected);
        let entries = agents.as_array().unwrap();
        assert!(
            entries
                .iter()
                .any(|agent| agent["role"] == "architect" && agent["model"] == sol)
        );
        assert!(
            entries
                .iter()
                .any(|agent| agent["stage"] == "implement" && agent["model"] == astra)
        );
        workflow(
            &[
                &["start", "team", "adaptive", goal, "--worktree", "off"][..],
                &team,
                &model,
                &available,
                &scoped,
            ]
            .concat(),
            0,
        );
        assert_eq!(handoff("team")["agents"], agents);
        assert_eq!(handoff("team")["planningModel"], sol);
        assert!(workflow(&["pass", "team", "No owner result"], 1).contains("subagent implementer"));

        let feature = preview(&[&["--route", "feature"][..], &model, &available, &scoped].concat());
        assert_eq!(feature["planningModel"], json!({"design":sol}));
        assert!(
            preview(&[&["--mode", "solo", "--size", "small"][..], &scoped].concat())
                .get("planningModel")
                .is_none()
        );
        assert!(
            preview(&[&["--route", "research"][..], &scoped].concat())
                .get("planningModel")
                .is_none()
        );
        let unavailable = [&["--models", astra][..], &scoped].concat();
        assert_eq!(
            preview(&[&model[..], &unavailable].concat())["blockers"],
            json!(["Requested planning model unavailable."])
        );
        assert!(
            workflow(
                &[
                    &["start", "unavailable", "adaptive", goal][..],
                    &model,
                    &unavailable
                ]
                .concat(),
                1
            )
            .contains("Requested planning model unavailable")
        );
        assert!(!root.join(".work/unavailable.yaml").exists());

        let result = preview(&[&solo[..], &model, &available, &scoped].concat());
        let agents = &result["agents"];
        workflow(
            &[
                &["start", "scoped", "adaptive", goal, "--worktree", "off"][..],
                &solo,
                &model,
                &available,
                &scoped,
            ]
            .concat(),
            0,
        );
        assert_eq!(&handoff("scoped")["agents"], agents);
        assert_eq!(handoff("scoped")["planningModel"], sol);
        assert!(
            agents
                .as_array()
                .unwrap()
                .iter()
                .all(|agent| agent["model"] == astra)
        );
        workflow(
            &[
                "pass",
                "scoped",
                "Expected stable order; actual reversed. tests/export.mjs reproduces.",
            ],
            0,
        );
        let state = handoff("scoped");
        assert_eq!(state["stage"], "design");
        assert_eq!(state["planningModel"], sol);
        assert!(state["last"].as_str().unwrap().contains("tests/export.mjs"));
        workflow(&["replan", "scoped", "Review the same constraints"], 0);
        assert_eq!(handoff("scoped")["planningModel"], sol);
        workflow(
            &[
                "replan",
                "scoped",
                "Use available Astra for design",
                "--planning-model",
                astra,
            ],
            0,
        );
        assert_eq!(handoff("scoped")["planningModel"], astra);
        workflow(
            &[
                "pass",
                "scoped",
                "Preserve order with the existing sort keys.",
            ],
            0,
        );
        let state = handoff("scoped");
        assert_eq!(state["stage"], "implement");
        assert!(state.get("planningModel").is_none());
        assert_eq!(&state["agents"], agents);
    }
}
