use super::{Workflow, common, git, title_command};
use serde_json::Value;

fn finish(f: &Workflow, role: &str, agent: &str) {
    f.run(&["work", "demo", agent, role, "inputs"]);
    f.run(&["finish", "demo", agent, "evidence"]);
}

fn contains(output: String, phrase: &str) {
    assert!(output.contains(phrase), "Expected {phrase:?} in {output}");
}

#[test]
fn generated_roles_match_the_documented_model_and_effort_for_every_assignment() {
    let f = Workflow::new();
    let guide = f.read("docs/agent-models.md");
    let registry: Value = serde_saphyr::from_str(&f.read(".agents/role-sources.yaml")).unwrap();
    for role in registry["roles"].as_object().unwrap().keys() {
        let file = format!(".codex/agents/{role}.toml");
        let content = f.read(&file);
        assert_eq!(content, common::read(common::repo(), &file));
        let spec: toml::Value = toml::from_str(&content).unwrap();
        let model = spec["model"].as_str().unwrap();
        let effort = spec["model_reasoning_effort"].as_str().unwrap();
        assert!(
            guide.contains(&format!("| {role} | `{model}` | `{effort}` |")),
            "{role}"
        );
    }
}

#[test]
fn workflow_selects_specialist_roles_by_scope_and_preserves_primary_owners() {
    let f = Workflow::new();
    let api = f.run(&["roles", "verify", "api,web"]);
    for role in ["qa.toml", "contract.toml", "reviewer.toml"] {
        assert!(api.contains(role), "{api}");
    }
    assert!(!f.run(&["roles", "verify", "ui"]).contains("contract.toml"));
    contains(f.run(&["roles", "diagnose"]), "explorer.toml");
    contains(f.run(&["roles", "compare", "mcp"]), "contract.toml");
    f.fail(&["roles", "invalid"]);
    f.fail(&["start", "demo", "feature", "test", "--roles", "qa"]);
    f.fail(&["start", "demo", "research", "test", "--roles", "release"]);
    f.fail(&[
        "start",
        "demo",
        "feature",
        "test",
        "--roles",
        "contract,contract",
    ]);
}

#[test]
fn solo_can_complete_multiple_explicit_checks_and_blocks_stale_or_cancelled_results() {
    let f = Workflow::new();
    git(&f.root, &["init", "-q"]);
    title_command(
        &f.root,
        r#"
import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
test("[demo] Retry role is installed", () => assert.ok(existsSync(".codex/agents/reviewer.toml")));
"#,
    );
    f.run(&[
        "start",
        "demo",
        "bugfix",
        "retry",
        "--roles",
        "explorer,reviewer,contract,release",
        "--mode",
        "solo",
        "--scope",
        "api",
    ]);
    let advance = || f.run(&["pass", "demo", "evidence"]);
    contains(f.fail(&["pass", "demo", "skip"]), "explorer");
    finish(&f, "explorer", "lead");
    for _ in 0..3 {
        advance();
    }
    assert!(
        f.run(&["status", "demo"])
            .lines()
            .any(|line| line.contains("required") && line.contains("contract"))
    );
    finish(&f, "reviewer", "lead");
    f.run(&["work", "demo", "lead", "contract", "review"]);
    f.run(&["cancel", "demo", "lead", "no result"]);
    contains(f.fail(&["verify", "demo", "skip"]), "contract");
    finish(&f, "contract", "lead");
    f.run(&["back", "demo", "verify", "repeat"]);
    let stale = f.fail(&["verify", "demo", "old"]);
    assert!(
        stale.contains("reviewer") || stale.contains("contract"),
        "{stale}"
    );
    finish(&f, "contract", "lead");
    finish(&f, "reviewer", "lead");
    f.put("README.md", "different candidate");
    f.fail(&["verify", "demo", "stale"]);
    finish(&f, "contract", "lead");
    finish(&f, "reviewer", "lead");
    f.run(&["work", "demo", "lead", "qa", "checking"]);
    contains(f.fail(&["verify", "demo", "skip"]), "finish");
    f.run(&["finish", "demo", "lead", "tested"]);
    f.run(&[
        "verify",
        "demo",
        "new evidence",
        "--manual",
        "Fixture review confirmed the retry contract",
    ]);
    f.fail(&["reclassify", "demo", "too late"]);
    contains(f.fail(&["pass", "demo", "skip"]), "release");
    finish(&f, "release", "lead");
    contains(advance(), "done");
}

#[test]
fn team_needs_both_primary_and_additional_agents_on_research_and_on_resume() {
    let f = Workflow::new();
    git(&f.root, &["init", "-q"]);
    f.run(&[
        "start",
        "demo",
        "research",
        "compare",
        "--mode",
        "team",
        "--roles",
        "explorer,contract",
    ]);
    f.run(&["pass", "demo", "discovery"]);
    finish(&f, "analyst", "a");
    finish(&f, "explorer", "lead");
    contains(f.fail(&["pass", "demo", "only lead"]), "explorer");
    finish(&f, "explorer", "b");
    f.run(&["pass", "demo", "collected"]);
    finish(&f, "contract", "c");
    contains(f.fail(&["pass", "demo", "no owner"]), "architect");
    f.run(&["block", "demo", "wait"]);
    f.run(&["resume", "demo", "go"]);
    finish(&f, "architect", "d");
    contains(f.fail(&["pass", "demo", "stale"]), "contract");
    f.put("README.md", "new comparison");
    finish(&f, "contract", "c");
    contains(f.fail(&["pass", "demo", "stale owner"]), "architect");
    finish(&f, "architect", "d");
    f.run(&["pass", "demo", "compared"]);
    contains(f.run(&["pass", "demo", "recommendations"]), "done");
}

#[test]
fn reclassify_preserves_bugfix_history_and_resets_assignments_at_feature_discovery() {
    let f = Workflow::new();
    let state = || serde_saphyr::from_str::<Value>(&f.read(".work/demo.yaml")).unwrap();
    f.run(&[
        "start", "demo", "bugfix", "retry", "--scope", "api", "--mode", "team", "--roles",
        "explorer",
    ]);
    f.run(&["block", "demo", "missing input"]);
    f.fail(&["reclassify", "demo", "blocked"]);
    f.run(&["resume", "demo", "ready"]);
    finish(&f, "explorer", "/root/map");
    f.run(&["work", "demo", "lead", "lead", "triage"]);
    contains(f.fail(&["reclassify", "demo", "still working"]), "finish");
    f.run(&["finish", "demo", "lead", "contract changes"]);
    let before = state();
    f.fail(&["reclassify", "demo", " "]);
    f.run(&["reclassify", "demo", "new requirements"]);
    let after = state();
    for key in [
        "version",
        "change",
        "goal",
        "roles",
        "mode",
        "scope",
        "uiBaseline",
    ] {
        assert_eq!(after[key], before[key], "{key}");
    }
    let history = after["history"].as_array().unwrap();
    let (event, previous) = history.split_last().unwrap();
    assert_eq!(previous, before["history"].as_array().unwrap());
    assert_eq!(event["fromRoute"], "bugfix");
    assert_eq!(event["toRoute"], "feature");
    assert_eq!(event["result"], "new requirements");
    assert_eq!(after["route"], "feature");
    assert_eq!(after["stage"], "discovery");
    f.fail(&["reclassify", "demo", "already feature"]);
    contains(f.fail(&["pass", "demo", "stale report"]), "explorer");
    finish(&f, "explorer", "/root/map");
    contains(
        f.run(&["pass", "demo", "new evidence"]),
        "active requirements",
    );
}
