use crate::support::{command, put, repo};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

struct Project {
    _temp: tempfile::TempDir,
    root: PathBuf,
}
impl Project {
    fn new(ids: &[&str]) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        command(
            Command::new("node")
                .current_dir(temp.path())
                .arg(repo().join("scripts/broccoli.mjs"))
                .args(["create", "project"]),
            0,
        );
        let project = Self { _temp: temp, root };
        fs::create_dir(project.root.join("node_modules")).unwrap();
        for name in ["yaml", "smol-toml"] {
            symlink(
                repo().join("node_modules").join(name),
                project.root.join("node_modules").join(name),
            )
            .unwrap();
        }
        project.put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        project.put(
            "package.json",
            r#"{"private":true,"scripts":{"check:ci":"node simulate.mjs"}}"#,
        );
        project.put("simulate.mjs", r#"
import fs from "node:fs";
fs.appendFileSync(".work/runs","run\n");
const passedTests = JSON.parse(fs.readFileSync("outcomes.json"));
const failed = fs.existsSync(".work/fail");
fs.appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE,JSON.stringify({name:"Cases",status:failed?"failed":"passed",diagnostic:failed?"Expected one saved item":undefined,durationMs:1,passedTests})+"\n");
if (failed) process.exitCode = 1;
"#);
        let items = ids
            .iter()
            .map(|id| format!("- `{id}` Check result\n"))
            .collect::<String>();
        project.put(
            "ROADMAP.md",
            &format!("## Now\n\n{items}\n## Next\n\n## Later\n\n## Ideas\n\n## Done\n"),
        );
        for id in ids {
            project.put(&format!("changes/{id}/proposal.md"), "## Goal\nSave\n## Why\nPersist\n## Approach\nWrite\n### Scenario: Save\nReload title\n");
            project.put(
                &format!("changes/{id}/design.md"),
                "[Proposal](proposal.md)\nWrite once.\n",
            );
            project.run(
                &[
                    "start",
                    id,
                    "feature",
                    "Save title",
                    "--mode",
                    "solo",
                    "--worktree",
                    "off",
                ],
                0,
            );
            for stage in ["discovery", "requirements", "design", "implement"] {
                project.run(&["pass", id, stage], 0);
            }
        }
        project
    }

    fn run(&self, args: &[&str], code: i32) -> String {
        command(
            Command::new("node")
                .current_dir(&self.root)
                .arg(".agents/scripts/workflow.mjs")
                .args(args),
            code,
        )
    }
    fn put(&self, name: &str, contents: &str) {
        put(&self.root, name, contents);
    }
    fn read(&self, path: impl AsRef<Path>) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }
    fn state(&self, id: &str) -> Value {
        serde_saphyr::from_str(&self.read(format!(".work/{id}.yaml"))).unwrap()
    }
}

#[test]
fn javascript_rollback_separates_acceptance_on_shared_ci() {
    let ids = ["miss", "green", "also"];
    let project = Project::new(&ids);
    project.put("outcomes.json", r#"["[green] Save","[also] Save"]"#);
    let payload = json!(ids.map(|id| json!({"id":id,"note":"Save and reopen"}))).to_string();
    assert!(
        project
            .run(&["batch", &payload], 1)
            .contains("Missing passing tests")
    );
    assert_eq!(project.read(".work/runs"), "run\n");
    assert_eq!(project.state("miss")["status"], "blocked");
    project.run(&["pass", "miss", "Bypass"], 1);
    for id in &ids[1..] {
        assert_eq!(
            project.state(id)["history"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["sharedFrom"],
            "miss"
        );
        project.run(&["pass", id, "Reviewed"], 0);
        assert_eq!(project.state(id)["status"], "done");
    }
    assert!(
        regex::Regex::new(r"## Now\s+- .miss.")
            .unwrap()
            .is_match(&project.read("ROADMAP.md"))
    );
}

#[test]
fn javascript_rollback_preserves_failed_expectations() {
    let project = Project::new(&["trial"]);
    project.put("outcomes.json", r#"["[trial] Save"]"#);
    project.put("save.test.js", "assert.equal(actual, 1)");
    project.put(".work/fail", "");
    project.run(&["verify", "trial", "Initial assertion"], 1);
    fs::remove_file(project.root.join(".work/fail")).unwrap();
    project.put("save.test.js", "assert.equal(items.length, 1)");
    project.run(&["resume", "trial", "Correct observation"], 0);
    assert!(
        project
            .run(&["verify", "trial", "Retry"], 1)
            .contains("expectation-change")
    );
    let retry = [
        "verify",
        "trial",
        "Retry",
        "--expectation-change",
        "Check the number of saved items",
    ];
    assert!(project.run(&retry, 1).contains("reviewer"));
    project.run(
        &[
            "work",
            "trial",
            "second",
            "reviewer",
            "Check intended result",
        ],
        0,
    );
    project.run(
        &[
            "finish",
            "trial",
            "second",
            "requirements-preserved A single saved item still required",
        ],
        0,
    );
    project.run(&retry, 0);
    let state = project.state("trial");
    let event = state["history"].as_array().unwrap().last().unwrap();
    assert_eq!(event["expectationChange"]["reviewer"], "second");
    assert_eq!(
        event["expectationChange"]["original"]["failures"],
        json!(["Cases"])
    );
    assert!(
        event["expectationChange"]["original"]["detail"]
            .as_str()
            .unwrap()
            .contains("Expected one saved item")
    );
    assert_eq!(event["verification"]["level"], "full");
}
