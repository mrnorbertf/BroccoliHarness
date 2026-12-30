use super::*;

#[test]
fn failed_or_stale_checks_cannot_satisfy_the_integration_gate() {
    let (temp, root) = project();
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let log = temp.path().join("checks.log");
    let fail_focused = temp.path().join("fail-focused");
    let fail_full = temp.path().join("fail-full");
    fs::write(&log, "").unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    for tool in ["cargo", "rustc"] {
        exec(
            &bin,
            tool,
            "#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho '1.98.0'\n",
        );
    }
    let inventory = js(
        r#"
        const {requiredFullChecks} = await import('./.agents/scripts/check-inventory.mjs');
        return requiredFullChecks('product',input,{});"#,
        json!(root),
    );
    let results = inventory
        .as_array()
        .unwrap()
        .iter()
        .map(|name| json!({"name":name,"durationMs":1,"status":"passed"}).to_string())
        .collect::<Vec<_>>()
        .join("\n");
    exec(
        &bin,
        "pnpm",
        &format!(
            r#"#!/bin/sh
case "$1" in
  --version) echo '11.25.0';;
  install) [ "$2" = --frozen-lockfile ];;
  check:ci) printf 'full\n' >> "$FIXTURE_LOG"
    [ ! -f "$FIXTURE_FAIL_FULL" ] || exit 1
    printf '%s\n' '{results}' >> "$BROCCOLI_CHECK_TIMINGS_FILE";;
  artifacts:validate) echo artifacts >> "$FIXTURE_LOG"; [ ! -f "$FIXTURE_FAIL_FOCUSED" ];;
  roadmap) echo roadmap >> "$FIXTURE_LOG"; sleep 0.3;;
  *) exit 2;;
esac
"#
        ),
    );
    put(
        &root,
        ".agents/scripts/check-runner.mjs",
        r#"
import assert from 'node:assert/strict';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
assert.deepEqual(process.argv.slice(2),['product','focused','docs']);
assert.notEqual(process.cwd(),process.env.FIXTURE_TASK);
const source=readFileSync('docs/verification-fixture.md','utf8').trim();
const failed=existsSync(process.env.FIXTURE_FAIL_FOCUSED);
appendFileSync(process.env.FIXTURE_LOG,'focused '+source+' '+process.env.FIXTURE_RUNTIME+'\n');
appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE,
    JSON.stringify({name:'Fixture docs',durationMs:1,status:failed?'failed':'passed'})+'\n');
process.exitCode=failed?1:0;
"#,
    );
    let id = "verify-docs";
    let task = root.join(".work/trees").join(id);
    let legacy = repo().join(".agents/scripts/workflow.mjs");
    let runtime = std::cell::Cell::new("base");
    let lifecycle = std::cell::Cell::new("pnpm workflow focused");
    let run = |action, args: &[&str], status| {
        checked(
            Command::new("node")
                .arg(&legacy)
                .args([action, id])
                .args(args)
                .current_dir(&root)
                .env("PATH", &path)
                .env("FIXTURE_LOG", &log)
                .env("FIXTURE_FAIL_FULL", &fail_full)
                .env("FIXTURE_FAIL_FOCUSED", &fail_focused)
                .env("FIXTURE_TASK", &task)
                .env("FIXTURE_RUNTIME", runtime.get())
                .env("npm_lifecycle_script", lifecycle.get()),
            status,
        )
    };
    let trace = || {
        fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let latest_step = |expected| {
        let data = state(&root, id);
        let event = data["history"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|item| item["action"] == "verify")
            .unwrap();
        assert_eq!(event["verification"]["level"], "focused");
        let step = event["verification"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["name"] == "Fixture docs")
            .unwrap();
        assert_eq!(step["status"], expected);
    };
    git(&root, &["init", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "Fixture baseline"]);
    let base = git(&root, &["rev-parse", "HEAD"]);
    run(
        "start",
        &["bugfix", "Fix documentation", "--mode", "solo"],
        0,
    );
    let file = "docs/verification-fixture.md";
    let update = |source: &str| {
        put(&task, file, &format!("{source}\n"));
        git(&task, &["add", file]);
        git(&task, &["commit", "-m", "Update fixture documentation"]);
    };
    update("first");
    for note in ["Diagnosis", "Design", "Implementation"] {
        run("pass", &[note], 0);
    }
    run("focused", &[], 0);
    lifecycle.set("pnpm workflow verify");
    run("verify", &["Reuse focused result"], 0);
    latest_step("reused");
    assert_eq!(trace(), ["focused first base"]);
    run("back", &["verify", "Compare revised candidate"], 0);
    run("focused", &[], 0);
    update("second");
    run("verify", &["Check changed file"], 0);
    latest_step("passed");
    assert!(trace().ends_with(&["focused first base".into(), "focused second base".into()]));
    run("back", &["verify", "Compare changed environment"], 0);
    run("focused", &[], 0);
    runtime.set("changed");
    fs::write(&fail_focused, "").unwrap();
    assert!(run("verify", &["Check changed environment"], 1).contains("Focused checks (1)"));
    latest_step("failed");
    assert!(trace().ends_with(&[
        "focused second base".into(),
        "focused second changed".into()
    ]));
    fs::remove_file(&fail_focused).unwrap();
    run("resume", &["Fixture failure resolved"], 0);
    run("verify", &["Retry under the same environment"], 0);
    latest_step("passed");
    assert!(trace().ends_with(&[
        "focused second changed".into(),
        "focused second changed".into()
    ]));
    run("pass", &["Deliver verified candidate"], 0);
    let tip = git(&task, &["rev-parse", "HEAD"]);
    fs::write(&fail_full, "").unwrap();
    assert!(run("merge", &[], 1).contains("Full CI must pass before merging"));
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), base);
    assert!(task.exists());
    assert_eq!(trace().last().unwrap(), "full");
    let history = state(&root, id)["history"].clone();
    let event = history.as_array().unwrap().last().unwrap();
    assert_eq!(event["action"], "integration");
    assert_eq!(event["status"], "blocked");
    fs::remove_file(&fail_full).unwrap();
    run("merge", &[], 1);
    run("resume", &["Resolved integration failure"], 0);
    run(
        "verify",
        &["Complete verification after failed integration", "--full"],
        0,
    );
    run("pass", &["Deliver rechecked task"], 0);
    run("merge", &[], 0);
    assert!(trace().ends_with(&["full".into(), "full".into()]));
    assert_eq!(
        state(&root, id)["history"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|event| event["action"] == "verify")
            .unwrap()["verification"]["level"],
        "full"
    );
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), tip);
    assert!(!task.exists());
}

fn title_fixture(root: &Path, test: &str) {
    fs::copy(
        repo().join("tests/fixtures/title-ci.mjs"),
        root.join("title-ci.mjs"),
    )
    .unwrap();
    put(
        root,
        "tests/acceptance.test.mjs",
        &format!("import test from 'node:test';\nimport assert from 'node:assert/strict';\n{test}"),
    );
}

fn review(root: &Path, id: &str) -> String {
    js(
        "const {review}=await import('./tests/ui-fixture.mjs');return review(input.root,input.id);",
        json!({"root":root,"id":id}),
    )
    .as_str()
    .unwrap()
    .into()
}

#[test]
fn requires_web_implementation_and_matching_tests_even_when_ci_succeeds() {
    let (_temp, root) = project();
    put(
        &root,
        "package.json",
        r#"{"private":true,"scripts":{"check:ci":"node title-ci.mjs"}}"#,
    );
    put(&root, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
    fs::remove_file(root.join("pnpm-lock.yaml")).unwrap();
    title_fixture(
        &root,
        r#"test("[next-task] Version changed",async()=>{
        if(process.env.BROCCOLI_SCENARIO_ID==="next-task") assert.equal((await import("../apps/web/src/existing.ts")).version,2);
    });"#,
    );
    put(
        &root,
        "ROADMAP.md",
        &read(&root, "ROADMAP.md").replace("first-scenario", "add-task"),
    );
    git(&root, &["init", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "Baseline"]);
    let id = "add-task";
    let task = root.join(".work/trees").join(id);
    let command = |id, action, args: &[&str], status| {
        checked(
            Command::new(binary())
                .args(["workflow", action, id])
                .args(args)
                .current_dir(&root),
            status,
        )
    };
    command(
        id,
        "start",
        &[
            "feature",
            "Add a task on Enter",
            "--scope",
            "web,ui",
            "--size",
            "large",
        ],
        0,
    );
    put(
        &task,
        "changes/add-task/proposal.md",
        "## Goal\nCreate a task.\n## Why\nSave time.\n## Approach\nSubmit on Enter.\n",
    );
    put(
        &task,
        "changes/add-task/design.md",
        "# Design\nTrim the title on submit per the [proposal](proposal.md).\n",
    );
    put(
        &task,
        "changes/add-task/ux.md",
        "# UX\nKeep focus per the [proposal](proposal.md) and [design](design.md).\n",
    );
    put(&task, "README.md", "Add a task on Enter.\n");
    for stage in ["discovery", "requirements", "design", "implement"] {
        let design;
        let mut args = vec!["ok"];
        if stage == "design" {
            design = ui_design();
            args.extend(["--ds", &design]);
        }
        command(id, "pass", &args, 0);
    }
    assert!(command(id, "focused", &[], 1).contains("Missing implementation"));
    assert!(
        command(id, "verify", &["ok", "--ds", &review(&task, id)], 1)
            .contains("Missing implementation")
    );
    command(id, "resume", &["Check the same candidate with full CI"], 0);
    assert!(
        command(
            id,
            "verify",
            &["ok", "--ds", &review(&task, id), "--full"],
            1
        )
        .contains("Missing implementation")
    );
    assert!(read(&root, ".work/reports/add-task/report.md").contains("Missing implementation"));
    command(id, "pass", &["ok"], 1);
    assert!(
        regex::Regex::new(r"## Now\s+- `add-task`")
            .unwrap()
            .is_match(&read(&root, "ROADMAP.md"))
    );
    command(
        id,
        "back",
        &["implement", "Implement the missing change"],
        0,
    );
    put(
        &task,
        "apps/web/src/task.ts",
        "export const title = (text: string) => text.trim();\n",
    );
    command(id, "pass", &["Candidate updated"], 0);
    assert!(
        command(id, "verify", &["Retry", "--ds", &review(&task, id)], 1)
            .contains("Missing passing tests")
    );
    command(id, "resume", &["Check manual bypass"], 0);
    assert!(
        command(
            id,
            "verify",
            &[
                "Retry",
                "--ds",
                &review(&task, id),
                "--manual",
                "Observed trimmed input"
            ],
            1
        )
        .contains("Missing passing tests")
    );
    command(id, "back", &["implement", "Add a matching test"], 0);
    title_fixture(
        &task,
        r#"test("[add-task] Trim title",async()=>assert.equal((await import("../apps/web/src/task.ts")).title(" A "),"A"));"#,
    );
    command(id, "pass", &["Test the actual function"], 0);
    assert!(
        command(
            id,
            "verify",
            &[
                "Retry",
                "--ds",
                &review(&task, id),
                "--manual",
                "Observed trimmed input"
            ],
            0
        )
        .contains("active deliver")
    );

    let id = "next-task";
    put(
        &root,
        "apps/web/src/existing.ts",
        "export const version = 1;\n",
    );
    command(
        id,
        "start",
        &[
            "feature",
            "Edit a task",
            "--scope",
            "web",
            "--worktree",
            "off",
        ],
        0,
    );
    for _ in 0..4 {
        command(id, "pass", &["ok"], 0);
    }
    put(&root, "docs/screenshot.png", "fixture");
    assert!(command(id, "verify", &["Documentation only"], 1).contains("Missing implementation"));
    command(id, "resume", &["Changed the existing file"], 0);
    put(
        &root,
        "apps/web/src/existing.ts",
        "export const version = 2;\n",
    );
    assert!(
        command(
            id,
            "verify",
            &["Retry", "--manual", "Checked version 2 in the fixture"],
            0
        )
        .contains("active deliver")
    );
}

mod focused_series {
    use super::*;
    use std::{ffi::OsString, path::PathBuf};

    const FIRST: &str = "series-first";
    const SECOND: &str = "series-second";
    const FIRST_FILE: &str = "docs/series-first.md";
    const SECOND_FILE: &str = "docs/series-second.md";

    struct Fixture {
        temp: tempfile::TempDir,
        root: PathBuf,
        path: OsString,
        base: String,
    }

    impl Fixture {
        fn new() -> Self {
            let (temp, root) = project();
            let bin = temp.path().join("bin");
            let path = std::env::join_paths(
                std::iter::once(bin.clone())
                    .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
            )
            .unwrap();
            for tool in ["cargo", "rustc"] {
                exec(
                    &bin,
                    tool,
                    "#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho '1.98.0'\n",
                );
            }
            let inventory = js(
                r#"
                const {requiredFullChecks} = await import('./.agents/scripts/check-inventory.mjs');
                return requiredFullChecks('product',input,{});"#,
                json!(root),
            );
            let results = inventory
                .as_array()
                .unwrap()
                .iter()
                .map(|name| json!({"name":name,"durationMs":1,"status":"passed"}).to_string())
                .collect::<Vec<_>>()
                .join("\n");
            exec(
                &bin,
                "pnpm",
                &format!(
                    r#"#!/bin/sh
case "$1" in
  --version) echo '11.25.0';;
  install) [ "$2" = --frozen-lockfile ];;
  artifacts:validate)
    if [ -f '{FIRST_FILE}' ]; then [ ! -f '{SECOND_FILE}' ]; else [ -f '{SECOND_FILE}' ]; fi;;
  roadmap) [ "$2" = check ];;
  check:ci)
    printf '%s %s\n' "$(git rev-parse HEAD)" "$BROCCOLI_SCENARIO_ID" >> "$FIXTURE_DIR/full-checks.log"
    if [ -f "$FIXTURE_DIR/fail-combined" ] && [ -f '{FIRST_FILE}' ] && [ -f '{SECOND_FILE}' ]; then
      printf '%s\n' '{{"name":"Combined fixture","durationMs":1,"status":"failed"}}' >> "$BROCCOLI_CHECK_TIMINGS_FILE"
      exit 1
    fi
    if [ -f "$FIXTURE_DIR/move-tip" ]; then
      git -C "$FIXTURE_ROOT/.work/trees/{FIRST}" -c core.hooksPath=/dev/null -c commit.gpgsign=false \
        commit --allow-empty -m 'Concurrent task update' || exit 2
    fi
    printf '%s\n' '{results}' >> "$BROCCOLI_CHECK_TIMINGS_FILE";;
  *) exit 2;;
esac
"#,
                ),
            );
            git(&root, &["init", "-b", "main"]);
            git(&root, &["add", "."]);
            git(&root, &["commit", "-m", "Fixture baseline"]);
            let base = git(&root, &["rev-parse", "HEAD"]);
            put(temp.path(), "full-checks.log", "");
            Self {
                temp,
                root,
                path,
                base,
            }
        }

        fn task(&self, id: &str) -> PathBuf {
            self.root.join(".work/trees").join(id)
        }

        fn workflow(&self, args: &[&str], status: i32) -> String {
            checked(
                Command::new(binary())
                    .arg("workflow")
                    .args(args)
                    .current_dir(&self.root)
                    .env("PATH", &self.path)
                    .env("FIXTURE_DIR", self.temp.path())
                    .env("FIXTURE_ROOT", &self.root)
                    .env("GIT_AUTHOR_NAME", "Fixture")
                    .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
                    .env("GIT_COMMITTER_NAME", "Fixture")
                    .env("GIT_COMMITTER_EMAIL", "test@example.invalid"),
                status,
            )
        }

        fn deliver(&self, id: &str, file: &str) -> String {
            self.workflow(
                &["start", id, "bugfix", "Fix documentation", "--mode", "solo"],
                0,
            );
            let task = self.task(id);
            put(&task, file, id);
            git(&task, &["add", file]);
            git(&task, &["commit", "-m", "Update fixture documentation"]);
            for note in ["Diagnosis", "Design", "Implementation"] {
                self.workflow(&["pass", id, note], 0);
            }
            self.workflow(&["verify", id, "Verify independently"], 0);
            self.workflow(&["pass", id, "Deliver focused result"], 0);
            let head = git(&task, &["rev-parse", "HEAD"]);
            let checkpoint = state(&self.root, id);
            assert_eq!(checkpoint["status"], "done");
            let verification = checkpoint["history"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|row| row["action"] == "verify")
                .unwrap();
            assert_eq!(verification["verification"]["level"], "focused");
            assert_eq!(verification["revision"], head);
            assert_eq!(verification["isolated"], true);
            head
        }

        fn trace(&self) -> String {
            read(self.temp.path(), "full-checks.log")
        }

        fn assert_preserved(&self, members: [(&str, &str); 2]) {
            assert_eq!(git(&self.root, &["rev-parse", "HEAD"]), self.base);
            for (id, tip) in members {
                assert_eq!(git(&self.task(id), &["rev-parse", "HEAD"]), tip);
                let branch = format!("refs/heads/codex/{id}");
                assert_eq!(git(&self.root, &["rev-parse", "--verify", &branch]), tip);
                assert_eq!(state(&self.root, id)["status"], "done");
            }
            assert_eq!(self.worktree_count(), 3);
        }

        fn worktree_count(&self) -> usize {
            git(&self.root, &["worktree", "list", "--porcelain"])
                .lines()
                .filter(|line| line.starts_with("worktree "))
                .count()
        }
    }

    #[test]
    fn share_one_full_run() {
        let fixture = Fixture::new();
        git(
            &fixture.root,
            &["config", "branch.main.mergeoptions", "--squash"],
        );
        let first = fixture.deliver(FIRST, FIRST_FILE);
        let second = fixture.deliver(SECOND, SECOND_FILE);
        assert!(fixture.trace().is_empty());

        fixture.workflow(&["series", FIRST, SECOND], 0);

        let head = git(&fixture.root, &["rev-parse", "HEAD"]);
        assert_eq!(fixture.trace(), format!("{head} {FIRST},{SECOND}\n"));
        for (id, tip) in [(FIRST, first), (SECOND, second)] {
            git(&fixture.root, &["merge-base", "--is-ancestor", &tip, &head]);
            assert!(!fixture.task(id).exists());
            let branch = format!("refs/heads/codex/{id}");
            assert!(git(&fixture.root, &["for-each-ref", &branch]).is_empty());
            let checkpoint = state(&fixture.root, id);
            let event = checkpoint["history"]
                .as_array()
                .unwrap()
                .iter()
                .rfind(|row| row["action"] == "series")
                .unwrap();
            assert_eq!(event["revision"], head);
            assert_eq!(event["verification"]["level"], "full");
            assert_eq!(event["isolated"], true);
        }
        assert_eq!(fixture.worktree_count(), 1);
    }

    #[test]
    fn block_a_combined_regression() {
        let fixture = Fixture::new();
        put(fixture.temp.path(), "fail-combined", "");
        let first = fixture.deliver(FIRST, FIRST_FILE);
        let second = fixture.deliver(SECOND, SECOND_FILE);
        assert!(fixture.trace().is_empty());

        fixture.workflow(&["series", FIRST, SECOND], 1);

        let trace = fixture.trace();
        assert_eq!(trace.lines().count(), 1);
        let (checked, members) = trace.trim_end().split_once(' ').unwrap();
        assert_eq!(members, format!("{FIRST},{SECOND}"));
        for tip in [&first, &second] {
            git(
                &fixture.root,
                &["merge-base", "--is-ancestor", tip, checked],
            );
        }
        fixture.assert_preserved([(FIRST, &first), (SECOND, &second)]);
        let checkpoint = state(&fixture.root, FIRST);
        let series = checkpoint["history"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|row| row["action"] == "series")
            .unwrap();
        assert_eq!(series["status"], "blocked");
        assert!(series["failedExpectations"].is_object());
        for id in [FIRST, SECOND] {
            assert!(state(&fixture.root, id).get("failedExpectations").is_none());
        }

        fs::remove_file(fixture.temp.path().join("fail-combined")).unwrap();
        fixture.workflow(&["series", FIRST, SECOND], 0);
        assert_eq!(fixture.trace().lines().count(), 2);
        assert_eq!(fixture.worktree_count(), 1);
    }

    #[test]
    fn reject_stale_members() {
        let fixture = Fixture::new();
        let first = fixture.deliver(FIRST, FIRST_FILE);
        let second = fixture.deliver(SECOND, SECOND_FILE);
        git(
            &fixture.task(FIRST),
            &["commit", "--allow-empty", "-m", "Change after delivery"],
        );
        let stale = git(&fixture.task(FIRST), &["rev-parse", "HEAD"]);
        assert_ne!(stale, first);

        fixture.workflow(&["series", FIRST, SECOND], 1);

        assert!(fixture.trace().is_empty());
        fixture.assert_preserved([(FIRST, &stale), (SECOND, &second)]);
    }

    #[test]
    fn reject_a_tip_that_moves_during_ci() {
        let fixture = Fixture::new();
        let first = fixture.deliver(FIRST, FIRST_FILE);
        let second = fixture.deliver(SECOND, SECOND_FILE);
        put(fixture.temp.path(), "move-tip", "");

        fixture.workflow(&["series", FIRST, SECOND], 1);

        assert_eq!(fixture.trace().lines().count(), 1);
        let stale = git(&fixture.task(FIRST), &["rev-parse", "HEAD"]);
        assert_ne!(stale, first);
        fixture.assert_preserved([(FIRST, &stale), (SECOND, &second)]);
    }
}
