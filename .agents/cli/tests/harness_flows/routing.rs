use crate::common::*;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink, path::Path};

fn workflow(dir: &Path, args: &[&str], code: i32) -> String {
    let mut cmd = vec!["workflow"];
    cmd.extend_from_slice(args);
    run(dir, &cmd, code)
}

#[test]
fn scoped_recommendations_survive_handoff_and_retry() {
    let (_temp, root) = project();
    let cli = |args: &[&str]| workflow(&root, args, 0);
    cli(&[
        "start", "task", "bugfix", "retry", "--scope", "api", "--mode", "solo",
    ]);
    let pass = || cli(&["pass", "task", "evidence"]);
    pass();
    assert!(pass().contains("broccoli-axum-development"));
    let verify = pass();
    assert!(verify.contains("broccoli-rust-testing"));
    assert!(!verify.contains("react") && !verify.contains("playwright"));
    assert!(cli(&["status", "task"]).contains("broccoli-rust-testing"));
    assert!(
        cli(&["back", "task", "implement", "changed input"]).contains("broccoli-axum-development")
    );
    let saved = state(&root, "task");
    assert_eq!(saved["scope"], json!(["api"]));
    assert_eq!(saved["mode"], "solo");
    workflow(
        &root,
        &["start", "bad", "feature", "x", "--scope", "unknown"],
        1,
    );
}

#[test]
fn pipeline_validates_scopes_and_deduplicates_skills() {
    let select = |stage: &str, scope: &str| workflow(repo(), &["skills", stage, scope], 0);
    let web = select("verify", "web,ui,e2e");
    assert_eq!(web.matches("broccoli-playwright-expert").count(), 1);
    assert!(
        web.contains("broccoli-react-testing") && web.contains("broccoli-better-accessibility")
    );
    assert!(!web.contains("axum"));
    workflow(repo(), &["skills", "invalid", "web"], 1);
    assert!(!select("findings", "api").contains("SKILL.md"));
    for stage in ["discovery", "findings", "deliver"] {
        let ui = select(stage, "ui");
        assert!(
            ui.contains("broccoli-tailwind-design-system")
                && ui.contains("broccoli-better-accessibility")
        );
    }
}

#[test]
fn generated_ai_and_mcp_workflows_select_ai_once() {
    let (_temp, root) = project();
    symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    let cli = |args: &[&str]| workflow(&root, args, 0);
    let skill = ".agents/skills/broccoli-ai/SKILL.md";
    for scope in ["ai", "mcp", "ai,mcp"] {
        let id = scope.replace(',', "-");
        assert_eq!(
            cli(&["skills", "implement", scope]).matches(skill).count(),
            1
        );
        cli(&[
            "start",
            &id,
            "bugfix",
            "Verify AI guidance",
            "--scope",
            scope,
        ]);
        cli(&["pass", &id, "Diagnosis recorded"]);
        cli(&["pass", &id, "Design recorded"]);
        let status = cli(&["status", &id]);
        assert!(status.lines().any(|s| s == "stage: implement"));
        assert_eq!(status.matches(skill).count(), 1);
        assert_eq!(
            state(&root, &id)["scope"],
            json!(scope.split(',').collect::<Vec<_>>())
        );
        for stage in ["deliver", "findings"] {
            assert!(!cli(&["skills", stage, scope]).contains(skill));
        }
    }
    assert!(!cli(&["skills", "implement", "backend"]).contains(skill));
}

#[test]
fn product_check_rejects_a_broken_parent_link() {
    let (_temp, root) = project();
    let path = ".agents/skills/broccoli-rust-patterns/BROCCOLI.md";
    put(
        &root,
        path,
        &read(&root, path).replace("github.com/affaan-m/ECC/", "github.com/invalid/invalid/"),
    );
    assert!(workflow(&root, &["check"], 1).contains("broccoli-rust-patterns"));
}

#[test]
fn research_scopes_select_matching_skills_in_harness_and_product() {
    let (_temp, root) = project();
    symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    let rea = ".agents/skills/broccoli-rea/SKILL.md";
    let reach = ".agents/skills/broccoli-agent-reach/SKILL.md";
    for dir in [repo(), root.as_path()] {
        for stage in ["discovery", "collect", "compare"] {
            for (scope, mut expected) in [
                ("search", vec![reach]),
                ("analogs", vec![rea]),
                ("search,analogs,search", vec![reach, rea]),
            ] {
                let text = workflow(dir, &["skills", stage, scope], 0);
                let mut actual: Vec<_> = text.trim().lines().collect();
                actual.sort_unstable();
                expected.sort_unstable();
                assert_eq!(actual, expected);
            }
        }
        let web = workflow(dir, &["skills", "collect", "web"], 0);
        assert!(!web.contains("broccoli-rea/") && !web.contains("broccoli-agent-reach"));
    }
    workflow(
        &root,
        &[
            "start",
            "survey",
            "research",
            "Compare options",
            "--scope",
            "search,analogs",
        ],
        0,
    );
    let collect = workflow(
        &root,
        &["pass", "survey", "Compare equivalent public scenarios"],
        0,
    );
    assert!(collect.contains(rea) && collect.contains(reach));
    workflow(&root, &["check"], 0);
}

#[test]
fn handoff_example_opens_in_workflow_status() {
    let (_temp, root) = project();
    let docs = read(repo(), "docs/harness.md");
    let example = docs
        .split_once("```yaml\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    let task: Value = serde_saphyr::from_str(example).unwrap();
    let id = task["change"].as_str().unwrap();
    put(&root, &format!(".work/{id}.yaml"), example);
    fs::copy(repo().join("ROADMAP.md"), root.join("ROADMAP.md")).unwrap();
    let result = workflow(&root, &["status", id], 0);
    assert!(result.contains("status: blocked") && result.contains("stage: verify"));
}

mod rust_cli {
    use super::*;
    #[test]
    fn keep_the_launcher_and_the_template_inventory_in_sync() {
        let source = repo().join(".agents/cli/src");
        let workspace = source.join("workspace");
        assert!(
            workspace.join("mod.rs").is_file(),
            "missing Workspace module"
        );
        let main = read(repo(), ".agents/cli/src/main.rs");
        assert!(
            main.lines()
                .zip(main.lines().skip(1))
                .any(|(attribute, module)| {
                    attribute.trim() == "#[cfg(harness_checkout)]"
                        && module.trim() == "mod workspace;"
                }),
            "Workspace must be gated to the Harness checkout"
        );
        let mut pending = vec![source];
        let mut expected = vec![
            ".agents/cli/run.sh".to_owned(),
            ".agents/cli/Cargo.toml".into(),
            ".agents/cli/Cargo.lock".into(),
        ];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if entry.file_type().unwrap().is_dir() {
                    if path != workspace {
                        pending.push(path);
                    }
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    expected.push(
                        path.strip_prefix(repo())
                            .unwrap()
                            .to_str()
                            .unwrap()
                            .to_owned(),
                    );
                }
            }
        }
        let inventory = read(repo(), "templates/files.txt");
        assert!(
            inventory
                .lines()
                .all(|name| !name.starts_with(".agents/cli/src/workspace/")),
            "Workspace must stay out of generated projects"
        );
        let mut actual = inventory
            .lines()
            .filter(|name| name.starts_with(".agents/cli/"))
            .collect::<Vec<_>>();
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected);
        let empty = tempfile::tempdir().unwrap();
        let out = std::process::Command::new("sh")
            .arg(repo().join(".agents/cli/run.sh"))
            .args(["roadmap", "check"])
            .current_dir(empty.path())
            .env("BROCCOLI_NATIVE_ONLY", "1")
            .env_remove("BROCCOLI_USE_JS")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("native:build"));
    }

    #[test]
    fn exercise_skill_selection_and_a_standalone_project() {
        let temp = tempfile::tempdir().unwrap();
        let cwd = temp.path();
        run(
            cwd,
            &["generator", "create", "filtered", "--skills", "roadmap"],
            0,
        );
        workflow(&cwd.join("filtered"), &["check"], 0);
        run(cwd, &["generator", "upgrade", "filtered", "--dry-run"], 0);
        run(
            cwd,
            &["generator", "create", "standalone", "--no-engine"],
            0,
        );
        let pkg: Value = serde_json::from_str(&read(cwd, "standalone/package.json")).unwrap();
        assert!(pkg["scripts"].get("workflow").is_none());
        assert!(
            pkg["scripts"]["check"]
                .as_str()
                .unwrap()
                .contains("cargo test")
        );
    }

    #[test]
    fn keep_qa_observations_public_and_tied_to_the_current_attempt() {
        let (_temp, root) = project();
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "Fixture"]);
        let revision = git(&root, &["rev-parse", "HEAD"]);
        let path = ".work/example.yaml";
        let checkpoint=json!({"version":1,"change":"example","route":"feature","mode":"solo","stage":"verify","status":"active","revision":revision,"history":[{"action":"start"}],"scenarios":["Create"]}).to_string();
        put(&root, path, &checkpoint);
        let observe =
            |text: &str, code| workflow(&root, &["observe", "example", "Create", text], code);
        let handoff = || {
            serde_json::from_str::<Value>(&workflow(&root, &["handoff", "example", "--qa"], 0))
                .unwrap()
        };
        observe("token exposed", 1);
        assert_eq!(read(&root, path), checkpoint);
        observe("First run", 0);
        observe("Created a project", 0);
        assert_eq!(
            state(&root, "example")["qa"]["lead"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(handoff()["rows"][0]["observation"], "Created a project");
        put(&root, "new-input", "changed");
        assert_eq!(handoff()["rows"][0]["source"], "gap");
    }
}

#[test]
fn creative_and_presentation_skills_follow_separate_routes() {
    let (_temp, root) = project();
    let select = |args: &[&str]| workflow(&root, args, 0);
    let creative = select(&["skills", "design", "creative"]);
    assert!(creative.contains("broccoli-antialgorithm"));
    for excluded in ["tailwind", "scrolltide", "visualize", "--ds"] {
        assert!(!creative.contains(excluded));
    }
    for scope in ["api", "web"] {
        let selected = select(&["skills", "design", scope]);
        for excluded in ["antialgorithm", "scrolltide", "visualize"] {
            assert!(!selected.contains(excluded));
        }
    }
    let ui = ui_design();
    for (scope, skill, other) in [
        ("landing", "broccoli-scrolltide", "broccoli-antialgorithm"),
        ("visualize", "broccoli-visualize", "broccoli-scrolltide"),
    ] {
        select(&["start", scope, "feature", "demo", "--scope", scope]);
        select(&["pass", scope, "brief"]);
        let missing = workflow(&root, &["pass", scope, "criteria"], 1);
        assert!(missing.contains("Missing ") && missing.contains("proposal.md"));
        for file in ["proposal.md", "design.md", "ux.md"] {
            put(
                &root,
                &format!("changes/{scope}/{file}"),
                &read(&root, &format!("changes/project-health/{file}")),
            );
        }
        select(&["pass", scope, "criteria"]);
        let design = select(&["status", scope]);
        assert!(design.contains(skill) && !design.contains(other));
        assert!(
            design.contains("broccoli-tailwind-design-system")
                && design.contains("broccoli-better-accessibility")
        );
        assert!(workflow(&root, &["pass", scope, "no decision"], 1).contains("--ds"));
        select(&["pass", scope, "decision", "--ds", &ui]);
        assert!(select(&["pass", scope, "built"]).contains(skill));
        assert!(workflow(&root, &["verify", scope, "missing evidence"], 1).contains("--ds"));
    }
    let combined = select(&["skills", "design", "ui,visualize,landing,creative,ui"]);
    for id in [
        "antialgorithm",
        "scrolltide",
        "visualize",
        "tailwind-design-system",
    ] {
        assert_eq!(
            combined.matches(&format!("broccoli-{id}/SKILL.md")).count(),
            1
        );
    }
}
