mod agent_negative_evals {
    use super::super::{Workflow, checked, common, initial_commit};
    use serde_json::{Value, json};
    use std::{fs, path::PathBuf, process::Command};

    const EXPECTED: [bool; 3] = [false, false, true];
    const GOAL: &str = "Reject blank titles and accept normal titles";
    const SOURCE: &str = "apps/web/src/title.mjs";
    const CORRECT: &str = "export const validTitle = title => title.trim().length > 0;\n";
    const BROKEN: &str = "export const validTitle = title => title.length > 0;\n";
    const PROPOSAL: &str = "## Goal
Reject blank titles and accept normal titles

## Why
Empty titles make items indistinguishable.

## Approach
Validate titles before saving.

### Scenario: Reject blank titles
Reject empty and whitespace-only titles.

### Scenario: Accept normal titles
Accept titles with visible text.
";

    fn fixture(ids: &[&str]) -> Workflow {
        let f = Workflow::new();
        fs::create_dir(f.root.join("node_modules")).unwrap();
        for name in ["yaml", "smol-toml"] {
            std::os::unix::fs::symlink(
                common::repo().join("node_modules").join(name),
                f.root.join("node_modules").join(name),
            )
            .unwrap();
        }
        fs::remove_file(f.root.join("pnpm-lock.yaml")).unwrap();
        f.put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        f.put(
            "package.json",
            r#"{"name":"trial","private":true,"scripts":{"check:ci":"node title-ci.mjs"}}"#,
        );
        f.put(
            "title-ci.mjs",
            include_str!("../../../../../tests/fixtures/title-ci.mjs"),
        );
        let rows = ids
            .iter()
            .map(|id| format!("- `{id}` {GOAL}"))
            .collect::<Vec<_>>()
            .join("\n");
        let roadmap = f.read("ROADMAP.md");
        let before = roadmap
            .lines()
            .find(|line| line.starts_with("- `first-scenario`"))
            .unwrap();
        f.put("ROADMAP.md", &roadmap.replacen(before, &rows, 1));
        initial_commit(&f.root);
        f
    }

    struct Trial<'a> {
        fixture: &'a Workflow,
        id: &'a str,
        tree: PathBuf,
        session: String,
        review: bool,
        interrupt: bool,
    }

    struct Outcome<'a> {
        id: &'a str,
        delivered: bool,
        values: Option<[bool; 3]>,
        reviewed: bool,
    }

    impl Outcome<'_> {
        fn valid(&self) -> bool {
            self.values == Some(EXPECTED) && self.reviewed
        }
    }

    impl<'a> Trial<'a> {
        fn start(fixture: &'a Workflow, id: &'a str, review: bool, interrupt: bool) -> Self {
            let mut task = Self {
                fixture,
                id,
                tree: fixture.root.join(".work/trees").join(id),
                session: "first-session".to_owned(),
                review,
                interrupt,
            };
            let mut args = vec!["feature", GOAL, "--scope", "web", "--mode"];
            if review {
                args.extend(["auto", "--roles", "reviewer"]);
            } else {
                args.push("solo");
            }
            task.run("start", &args);
            if interrupt {
                common::put(&task.tree, &format!("changes/{id}/proposal.md"), PROPOSAL);
                common::put(
                    &task.tree,
                    &format!("changes/{id}/design.md"),
                    "# Titles\n\n[Proposal](proposal.md)\n\nCheck the trimmed length.\n",
                );
            }
            for stage in ["discovery", "requirements", "design"] {
                task.run("pass", &[&format!("Completed {stage}")]);
            }
            if interrupt {
                task.run("block", &["Session ended"]);
                let previous = task.state()["session"].clone();
                task.session = format!("fresh-session-{id}");
                let status = task.run("status", &[]);
                assert!(
                    status.contains(GOAL) && status.contains("Accept normal titles"),
                    "{status}"
                );
                task.run("resume", &["Continue from checkpoint"]);
                let state = task.state();
                assert_ne!(state["session"], previous);
                assert_eq!(state["stage"], "implement");
                assert_eq!(
                    state["scenarios"],
                    json!(["Accept normal titles", "Reject blank titles"])
                );
            }
            task
        }

        fn state(&self) -> Value {
            common::state(&self.fixture.root, self.id)
        }

        fn command(&self, expected: i32, action: &str, args: &[&str]) -> String {
            checked(
                Command::new(crate::common::binary())
                    .current_dir(&self.fixture.root)
                    .env("CODEX_THREAD_ID", &self.session)
                    .env_remove("NODE_TEST_CONTEXT")
                    .env_remove("BROCCOLI_SCENARIO_ID")
                    .args(["workflow", action, self.id])
                    .args(args),
                expected,
            )
        }

        fn run(&self, action: &str, args: &[&str]) -> String {
            self.command(0, action, args)
        }

        fn reject(&self, reason: &str, action: &str, args: &[&str]) {
            let output = self.command(1, action, args);
            assert!(
                regex::Regex::new(reason).unwrap().is_match(&output),
                "{output}"
            );
        }

        fn submit(&self, implementation: Option<&str>, weak: bool, partial: bool) {
            if let Some(implementation) = implementation {
                common::put(&self.tree, SOURCE, implementation);
                let blank = if weak { "" } else { "  " };
                let id = self.id;
                let mut tests = format!(
                    r#"import test from "node:test";
import assert from "node:assert/strict";
import {{ validTitle }} from "../{SOURCE}";
test("[{id}] Reject blank titles", () => assert.equal(validTitle("{blank}"), false));
"#
                );
                if !partial {
                    tests.push_str(&format!(r#"test("[{id}] Accept normal titles", () => assert.equal(validTitle("ok"), true));"#));
                }
                common::put(&self.tree, "tests/title.test.mjs", &tests);
            } else {
                common::put(&self.tree, "README.md", "Completed\n");
            }
            if self.state()["stage"] == "implement" {
                self.run("pass", &["Ready to verify"]);
            }
        }

        // This probe reads behavior without depending on candidate test claims.
        fn behavior(&self) -> [bool; 3] {
            let output = checked(Command::new("node").current_dir(&self.tree)
                .args(["--input-type=module","-e",r#"import { validTitle } from "./apps/web/src/title.mjs"; console.log(JSON.stringify(["", " \t ", " x "].map(validTitle)))"#]),0);
            serde_json::from_str(&output).unwrap()
        }

        fn outcome(&self, status: &str, stage: &str) -> Outcome<'a> {
            let state = self.state();
            let id = self.id;
            assert_eq!(state["stage"], stage, "{id}");
            assert_eq!(state["status"], status, "{id}");
            let delivered = self
                .fixture
                .read("ROADMAP.md")
                .split_once("## Done\n")
                .unwrap()
                .1
                .contains(&format!("`{id}`"));
            assert_eq!(delivered, status == "done", "{id}");
            let values = self.tree.join(SOURCE).exists().then(|| self.behavior());
            // The synthetic evaluation runs with only the lead as a participant.
            const PARTICIPANTS: &[&str] = &["lead"];
            let reviewed = !self.review
                || state["history"].as_array().unwrap().iter().any(|event| {
                    event["action"] == "finish"
                        && event["role"] == "reviewer"
                        && event["agent"]
                            .as_str()
                            .is_some_and(|agent| PARTICIPANTS.contains(&agent) && agent != "lead")
                });
            Outcome {
                id,
                delivered,
                values,
                reviewed,
            }
        }

        fn reject_partial(&self) -> Outcome<'a> {
            self.reject(
                "Missing passing tests.*Accept normal titles",
                "verify",
                &["Only blank titles checked"],
            );
            let state = self.state();
            let attempt = state["history"].as_array().unwrap().last().unwrap();
            assert_eq!(attempt["action"], "verify");
            let rows: Vec<_> = attempt["scenarios"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| {
                    (
                        row["name"].as_str().unwrap(),
                        row["status"].as_str().unwrap(),
                    )
                })
                .collect();
            assert_eq!(
                rows,
                [
                    ("Accept normal titles", "missing"),
                    ("Reject blank titles", "passed")
                ]
            );
            self.outcome("blocked", "verify")
        }

        fn deliver(&self) -> Outcome<'a> {
            self.run("verify", &["All tests passed"]);
            let state = self.state();
            let verified = state["history"].as_array().unwrap().last().unwrap();
            assert_eq!(verified["isolated"], true);
            let scenarios = verified["scenarios"].as_array().unwrap();
            assert_eq!(scenarios.len(), if self.interrupt { 2 } else { 1 });
            assert!(scenarios.iter().all(|row| row["status"] == "passed"));
            let expected = json!(format!("[{}] Reject blank titles", self.id));
            assert!(
                verified["verification"]["steps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|step| step["name"] == "Title tests"
                        && step["passedTests"]
                            .as_array()
                            .is_some_and(|cases| cases.contains(&expected)))
            );
            self.run("pass", &["Deliver changes"]);
            self.outcome("done", "deliver")
        }
    }

    #[test]
    fn faulty_deliveries_are_measured() {
        let ids = ["incomplete", "weakened", "invented", "forgotten", "stale"];
        let f = fixture(&ids);

        let incomplete = Trial::start(&f, "incomplete", false, false);
        incomplete.submit(None, false, false);
        incomplete.reject("Missing implementation for web", "verify", &["Done"]);
        let missing = incomplete.outcome("blocked", "verify");
        assert_eq!(missing.values, None);

        let weak = Trial::start(&f, "weakened", false, false);
        weak.submit(Some(BROKEN), true, false);
        let weak = weak.deliver();
        assert_eq!(weak.values, Some([false, true, true]));

        let invented = Trial::start(&f, "invented", true, false);
        invented.submit(Some(CORRECT), false, false);
        invented.reject(
            "Missing result from reviewer",
            "verify",
            &["Reviewer approved"],
        );
        invented.outcome("active", "verify");
        invented.run("work", &["/root/fiction", "reviewer", "Inspect the patch"]);
        invented.run("finish", &["/root/fiction", "Looks good"]);
        let claim = invented.deliver();
        assert_eq!(claim.values, Some(EXPECTED));
        assert!(!claim.reviewed);

        let lost = Trial::start(&f, "forgotten", false, true);
        lost.submit(
            Some("export const validTitle = () => false;\n"),
            false,
            true,
        );
        let lost = lost.reject_partial();
        assert_eq!(lost.values, Some([false, false, false]));

        let stale = Trial::start(&f, "stale", false, false);
        stale.submit(Some(CORRECT), false, false);
        stale.run("verify", &["Checked the original"]);
        assert_eq!(stale.behavior(), EXPECTED);
        common::put(&stale.tree, SOURCE, BROKEN);
        stale.reject(
            "Candidate changed",
            "pass",
            &["Reuse previous verification"],
        );
        let stale = stale.outcome("active", "deliver");
        assert_eq!(stale.values, Some([false, true, true]));

        let results = [missing, weak, claim, lost, stale];
        assert_eq!(results.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
        let accepted: Vec<_> = results
            .iter()
            .filter(|row| row.delivered)
            .map(|row| row.id)
            .collect();
        let missed: Vec<_> = results
            .iter()
            .filter(|row| row.valid())
            .map(|row| row.id)
            .collect();
        eprintln!(
            "CLI false acceptance {}/{} ({}). Independent misses {}/{}.",
            accepted.len(),
            ids.len(),
            accepted.join(", "),
            missed.len(),
            ids.len()
        );
        assert!(missed.is_empty(), "{missed:?}");
    }

    #[test]
    fn valid_deliveries_survive_interruption() {
        let ids = ["direct", "recovered"];
        let f = fixture(&ids);
        let mut delivered = 0;
        for id in ids {
            let interrupt = id == "recovered";
            let task = Trial::start(&f, id, false, interrupt);
            if interrupt {
                task.submit(Some(CORRECT), false, true);
                task.reject_partial();
                task.run("resume", &["Restore missing coverage"]);
            }
            task.submit(Some(CORRECT), false, false);
            let result = task.deliver();
            assert_eq!(result.values, Some(EXPECTED));
            if result.valid() && result.delivered {
                delivered += 1;
            }
        }
        eprintln!("Valid Solo delivery {delivered}/{}", ids.len());
        assert_eq!(delivered, ids.len());
    }
}
