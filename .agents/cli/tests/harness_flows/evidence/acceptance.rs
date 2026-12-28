use super::*;

struct AcceptanceProject {
    _temp: TempDir,
    root: PathBuf,
}

impl AcceptanceProject {
    fn new(ids: &[&str]) -> Self {
        let (temp, root) = project();
        put(&root, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        put(
            &root,
            "package.json",
            &json!({"private":true,"scripts":{"check:ci":"node simulate.mjs"}}).to_string(),
        );
        put(
            &root,
            "simulate.mjs",
            r#"import fs from "node:fs";
fs.appendFileSync(".work/runs", "run\n");
const passedTests = JSON.parse(fs.readFileSync("outcomes.json"));
const failed = fs.existsSync(".work/fail");
fs.appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE, JSON.stringify({
    name: "Cases", status: failed ? "failed" : "passed", durationMs: 1, passedTests,
    diagnostic: failed ? "Expected one saved item" : undefined,
}) + "\n");
if (failed) process.exitCode = 1;
"#,
        );
        let rows: String = ids
            .iter()
            .map(|id| format!("- `{id}` Check result\n"))
            .collect();
        put(
            &root,
            "ROADMAP.md",
            &format!("## Now\n\n{rows}\n## Next\n\n## Later\n\n## Ideas\n\n## Done\n"),
        );
        let fixture = Self { _temp: temp, root };
        for id in ids {
            put(
                &fixture.root,
                &format!("changes/{id}/proposal.md"),
                "## Goal\nSave\n## Why\nPersist\n## Approach\nWrite\n### Scenario: Save\nReload title\n",
            );
            put(
                &fixture.root,
                &format!("changes/{id}/design.md"),
                "[Proposal](proposal.md)\nWrite once.\n",
            );
            fixture.run(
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
            for note in ["discovery", "requirements", "design", "implement"] {
                fixture.run(&["pass", id, note], 0);
            }
        }
        fixture
    }

    fn run(&self, args: &[&str], status: i32) -> String {
        let mut full = vec!["workflow"];
        full.extend_from_slice(args);
        run(&self.root, &full, status)
    }

    fn state(&self, id: &str) -> Value {
        state(&self.root, id)
    }
}

mod acceptance_proof {
    use super::*;

    #[test]
    fn separate_acceptance_on_shared_ci() {
        let ids = ["miss", "green", "also"];
        let fixture = AcceptanceProject::new(&ids);
        put(
            &fixture.root,
            "outcomes.json",
            r#"["[green] Save","[also] Save"]"#,
        );
        let batch = json!(ids.map(|id| json!({"id":id,"note":"Save and reopen"}))).to_string();
        matches(&fixture.run(&["batch", &batch], 1), "Missing passing tests");
        assert_eq!(read(&fixture.root, ".work/runs"), "run\n");
        assert_eq!(fixture.state("miss")["status"], "blocked");
        fixture.run(&["pass", "miss", "Bypass"], 1);
        for id in &ids[1..] {
            let state = fixture.state(id);
            assert_eq!(
                state["history"].as_array().unwrap().last().unwrap()["sharedFrom"],
                "miss"
            );
            fixture.run(&["pass", id, "Reviewed"], 0);
            assert_eq!(fixture.state(id)["status"], "done");
        }
        matches(&read(&fixture.root, "ROADMAP.md"), r"## Now\s+- .miss.");
    }

    #[test]
    fn preserve_failed_expectations() {
        let fixture = AcceptanceProject::new(&["trial"]);
        let root = &fixture.root;
        put(root, "outcomes.json", r#"["[trial] Save"]"#);
        put(root, "save.test.js", "assert.equal(actual, 1)");
        put(root, ".work/fail", "");
        fixture.run(&["verify", "trial", "Initial assertion"], 1);
        fs::remove_file(root.join(".work/fail")).unwrap();
        put(root, "save.test.js", "assert.equal(items.length, 1)");
        fixture.run(&["resume", "trial", "Correct observation"], 0);
        matches(
            &fixture.run(&["verify", "trial", "Retry"], 1),
            "expectation-change",
        );
        let retry = [
            "verify",
            "trial",
            "Retry",
            "--expectation-change",
            "Check the number of saved items",
        ];
        matches(&fixture.run(&retry, 1), "reviewer");
        fixture.run(
            &[
                "work",
                "trial",
                "second",
                "reviewer",
                "Check intended result",
            ],
            0,
        );
        fixture.run(
            &[
                "finish",
                "trial",
                "second",
                "requirements-preserved A single saved item still required",
            ],
            0,
        );
        fixture.run(&retry, 0);
        let state = fixture.state("trial");
        let event = state["history"].as_array().unwrap().last().unwrap();
        assert_eq!(event["expectationChange"]["reviewer"], "second");
        assert_eq!(
            event["expectationChange"]["original"]["failures"],
            json!(["Cases"])
        );
        matches(
            event["expectationChange"]["original"]["detail"]
                .as_str()
                .unwrap(),
            "Expected one saved item",
        );
        assert_eq!(event["verification"]["level"], "full");
    }
}
