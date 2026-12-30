use super::{Workflow, checked, common, git, initial_commit};
use std::{fs, path::PathBuf, process::Command};

fn fixture() -> Workflow {
    let f = Workflow::new();
    f.put(
        "package.json",
        r#"{"private":true,"scripts":{"check:ci":"node ci.mjs"}}"#,
    );
    f.put("pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
    fs::remove_file(f.root.join("pnpm-lock.yaml")).unwrap();
    f.put(
        "ci.mjs",
        r#"
import { strictEqual } from "node:assert";
import { existsSync, readFileSync } from "node:fs";
strictEqual(readFileSync("task.txt", "utf8"), "verified");
strictEqual(existsSync("other.txt"), false);
"#,
    );
    initial_commit(&f.root);
    f
}

fn tree(f: &Workflow, id: &str) -> PathBuf {
    f.root.join(".work/trees").join(id)
}

fn complete(f: &Workflow, id: &str, check_stale: bool, commit: bool) -> String {
    let target = tree(f, id);
    common::put(&target, "task.txt", "verified");
    if commit {
        git(&target, &["add", "task.txt"]);
        git(&target, &["commit", "-m", "Implement task"]);
    }
    for stage in ["diagnose", "design", "implement"] {
        f.run(&["pass", id, &format!("{stage} accepted")]);
    }
    if check_stale {
        use std::{env, os::unix::fs::PermissionsExt};
        let stub = f.root.join(".work/pnpm");
        f.put(
            ".work/pnpm",
            "#!/bin/sh\n[ \"$1\" = \"--version\" ] && echo \"10.0.0\" || touch ran\n",
        );
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
        let path = env::join_paths(
            std::iter::once(f.root.join(".work"))
                .chain(env::split_paths(&env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let output = checked(
            Command::new(crate::common::binary())
                .current_dir(&f.root)
                .env("PATH", path)
                .args(["workflow", "verify", id, "Check environment"]),
            1,
        );
        assert!(
            output
                .lines()
                .any(|line| line.contains("Preflight failed") && line.contains("11.25.0")),
            "{output}"
        );
        assert!(f.read(".work/feedback.jsonl").contains("verify.preflight"));
        assert!(!target.join("ran").exists());
        fs::remove_file(stub).unwrap();
        f.run(&["resume", id, "Correct pnpm available"]);
    }
    f.run(&["verify", id, "Fixture check"]);
    if check_stale {
        common::put(&target, "task.txt", "changed after verification");
        let output = f.fail(&["pass", id, "Reject stale evidence"]);
        assert!(output.contains("Candidate changed"), "{output}");
        git(&target, &["restore", "task.txt"]);
    }
    f.run(&["pass", id, "Delivered"]);
    git(&target, &["rev-parse", "HEAD"])
}

#[test]
fn named_git_tasks_use_their_own_worktree_through_verify_delivery_and_merge() {
    let f = fixture();
    let base = git(&f.root, &["rev-parse", "HEAD"]);
    f.run(&["start", "example", "bugfix", "Isolated task"]);
    let target = tree(&f, "example");
    assert!(target.exists());
    assert_eq!(git(&target, &["branch", "--show-current"]), "codex/example");
    assert_eq!(git(&target, &["rev-parse", "HEAD"]), base);
    f.put("other.txt", "other task in progress");
    let tip = complete(&f, "example", true, true);
    f.run(&["cleanup"]);
    assert!(target.exists());
    assert_eq!(f.read("other.txt"), "other task in progress");
    assert_eq!(git(&f.root, &["rev-parse", "HEAD"]), base);
    assert!(!f.root.join("task.txt").exists());
    fs::remove_file(f.root.join("other.txt")).unwrap();

    f.run(&["merge", "example"]);
    assert_eq!(git(&f.root, &["rev-parse", "HEAD"]), tip);
    assert_eq!(f.read("task.txt"), "verified");
    assert!(!target.exists());
    assert_eq!(git(&f.root, &["branch", "--list", "codex/example"]), "");
}

#[test]
fn cleanup_retires_a_clean_externally_merged_task_and_keeps_private_files_and_unfinished_tasks() {
    let f = fixture();
    f.run(&["start", "example", "bugfix", "Completed example"]);
    let tip = complete(&f, "example", false, true);
    let target = tree(&f, "example");
    git(&f.root, &["merge", "--ff-only", "codex/example"]);
    assert_eq!(git(&f.root, &["rev-parse", "HEAD"]), tip);
    common::put(&target, ".env", "PRIVATE=fixture");
    f.run(&["start", "unfinished", "bugfix", "Work in progress"]);
    assert_eq!(git(&target, &["status", "--porcelain"]), "");
    let refused = Command::new(crate::common::binary())
        .current_dir(&f.root)
        .args(["workflow", "cleanup", "example"])
        .output()
        .unwrap();
    assert!(matches!(refused.status.code(), Some(0 | 1)), "{refused:?}");
    assert_eq!(common::read(&target, ".env"), "PRIVATE=fixture");
    fs::remove_file(target.join(".env")).unwrap();
    git(&target, &["update-index", "--assume-unchanged", "task.txt"]);
    common::put(&target, "task.txt", "local edit");
    f.run(&["cleanup"]);
    assert_eq!(common::read(&target, "task.txt"), "local edit");
    git(
        &target,
        &["update-index", "--no-assume-unchanged", "task.txt"],
    );
    git(&target, &["restore", "task.txt"]);

    f.run(&["status", "example"]);
    assert!(!target.exists());
    f.run(&["cleanup"]);
    assert!(tree(&f, "unfinished").exists());
    assert_eq!(git(&f.root, &["branch", "--list", "codex/example"]), "");
    git(&f.root, &["branch", "codex/example", &tip]);
    git(
        &f.root,
        &["worktree", "add", target.to_str().unwrap(), "codex/example"],
    );
    f.run(&["cleanup"]);
    assert!(tree(&f, "unfinished").exists());
    assert!(
        target.exists(),
        "a recreated worktree belongs to its new owner"
    );
}

mod rust_workspace {
    use super::*;
    #[test]
    fn keep_local_work_after_opt_out() {
        let f = fixture();
        let previous = git(&f.root, &["worktree", "list", "--porcelain"]);
        f.run(&[
            "start",
            "example",
            "bugfix",
            "Local task",
            "--worktree",
            "off",
        ]);
        assert!(!tree(&f, "example").exists());
        assert_eq!(git(&f.root, &["worktree", "list", "--porcelain"]), previous);
        assert!(f.run(&["status", "example"]).contains("stage: diagnose"));
        let checkpoint: serde_json::Value =
            serde_saphyr::from_str(&f.read(".work/example.yaml")).unwrap();
        assert_eq!(checkpoint["stage"], "diagnose");
        assert_eq!(checkpoint["change"], "example");
        failed_roadmap_transition();
    }
}

fn failed_roadmap_transition() {
    let f = fixture();
    let before = f.read("ROADMAP.md");
    f.put(".work/roadmap.lock", "busy");
    let start = [
        "start",
        "first-scenario",
        "feature",
        "Deliver the first scenario",
    ];
    f.fail(&start);
    assert!(!tree(&f, "first-scenario").exists());
    assert!(!f.root.join(".work/first-scenario.yaml").exists());
    assert_eq!(f.read(".work/roadmap.lock"), "busy");
    assert_eq!(f.read("ROADMAP.md"), before);
    fs::remove_file(f.root.join(".work/roadmap.lock")).unwrap();
    f.run(&start);
    assert!(tree(&f, "first-scenario").exists());
    assert_eq!(
        git(&f.root, &["worktree", "list", "--porcelain"])
            .matches("worktree ")
            .count(),
        2
    );
}

const DEPENDENCY_ROADMAP: &str = "# Roadmap

## Now

## Next

- `dependent` (after prerequisite) Extend the first task.
- `indirect` (after manual) Extend a transitive task.
- `prerequisite` Create task.txt.

## Later

## Ideas

## Done

- `manual` (after prerequisite) Review the result.
";

fn pending_prerequisite(f: &Workflow) {
    let next = common::run(&f.root, &["roadmap", "next"], 0);
    assert!(next.contains("No available goals in Next"), "{next}");
    let status = common::run(&f.root, &["roadmap", "status"], 0);
    assert!(
        status
            .lines()
            .any(|line| line.contains("awaiting integration") && line.contains("prerequisite")),
        "{status}"
    );
    for (id, flags) in [
        ("dependent", &[][..]),
        ("indirect", &["--worktree", "off"][..]),
    ] {
        let original = f.read("ROADMAP.md");
        let mut args = vec!["start", id, "bugfix", "Extend task.txt"];
        args.extend(flags);
        let output = f.fail(&args).to_ascii_lowercase();
        assert!(
            output.contains("integrat") && output.contains("prerequisite"),
            "{output}"
        );
        assert!(!f.root.join(".work").join(format!("{id}.yaml")).exists());
        assert!(!tree(f, id).exists());
        assert_eq!(f.read("ROADMAP.md"), original);
    }
}

#[test]
fn accepted_commit_gates_direct_and_indirect_dependents_until_available_in_head() {
    let f = fixture();
    f.put("ROADMAP.md", DEPENDENCY_ROADMAP);
    f.run(&["start", "prerequisite", "bugfix", "Create task.txt"]);
    let tip = complete(&f, "prerequisite", false, true);
    pending_prerequisite(&f);
    f.run(&["merge", "prerequisite"]);
    let next = common::run(&f.root, &["roadmap", "next"], 0);
    assert!(next.contains("Next up · dependent"), "{next}");
    f.run(&["start", "dependent", "bugfix", "Extend task.txt"]);
    let target = tree(&f, "dependent");
    assert_eq!(git(&target, &["rev-parse", "HEAD"]), tip);
    assert_eq!(common::read(&target, "task.txt"), "verified");
    f.run(&[
        "start",
        "indirect",
        "bugfix",
        "Extend task.txt",
        "--worktree",
        "off",
    ]);
    assert_eq!(f.read("task.txt"), "verified");
}

#[test]
fn dirty_acceptance_does_not_unblock_dependents_even_when_its_head_is_integrated() {
    let f = fixture();
    f.put("ROADMAP.md", DEPENDENCY_ROADMAP);
    f.run(&["start", "prerequisite", "bugfix", "Create task.txt"]);
    assert_eq!(
        complete(&f, "prerequisite", false, false),
        git(&f.root, &["rev-parse", "HEAD"])
    );
    pending_prerequisite(&f);
}

#[test]
fn verification_plan_survives_the_worktree_lifecycle_in_both_runners() {
    use serde_json::json;

    for rollback in [false, true] {
        let f = fixture();
        let run = |args: &[&str]| {
            if rollback {
                checked(
                    Command::new("node")
                        .arg(common::repo().join(".agents/scripts/workflow.mjs"))
                        .current_dir(&f.root)
                        .args(args),
                    0,
                )
            } else {
                f.run(args)
            }
        };
        run(&["start", "books", "bugfix", "Keep saved books"]);
        let target = tree(&f, "books");
        common::put(
            &target,
            "changes/books/proposal.md",
            "\
## Goal
Keep saved books.
## Why
Readers should be able to reopen their library.
## Approach
Exercise saving and reopening.
### Scenario: Save
- Fixture: Empty library
- Evidence: One book appears
### Scenario: Reopen
- Fixture: Saved library
- Evidence: One book remains
",
        );
        common::put(
            &target,
            "changes/books/design.md",
            "[Proposal](proposal.md)\nPersist each book once.\n",
        );
        run(&["pass", "books", "Diagnosed loss"]);
        run(&["pass", "books", "Approve both cases"]);
        let before = common::state(&f.root, "books");
        assert_eq!(before["stage"], "implement");
        let plan = &before["verificationPlan"];
        assert_eq!(
            plan["criteria"],
            json!([
                {"criterion":"Reopen","check":"[books] Reopen","fixture":"Saved library","evidence":"One book remains"},
                {"criterion":"Save","check":"[books] Save","fixture":"Empty library","evidence":"One book appears"}
            ]),
            "rollback={rollback}"
        );
        assert_eq!(plan["groups"], json!(["full"]));
        assert!(!plan["reason"].as_str().unwrap().is_empty());

        super::title_command(
            &target,
            r#"
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const books = () => JSON.parse(readFileSync("books.json", "utf8"));
test("[books] Save", () => assert.equal(books().length, 1));
test("[books] Reopen", () => assert.deepEqual(books(), ["Dune"]));
"#,
        );
        common::put(&target, "books.json", r#"["Dune"]"#);
        run(&["pass", "books", "Added both checks"]);
        run(&["verify", "books", "Run both cases", "--full"]);
        let after = common::state(&f.root, "books");
        assert_eq!(after["stage"], "deliver");
        assert_eq!(after["verificationPlan"], *plan);
        let event = after["history"].as_array().unwrap().last().unwrap();
        let delta = &event["checkChanges"];
        assert_eq!(delta["selected"], json!(["full"]));
        assert_eq!(delta["added"], json!([]));
        assert_eq!(delta["removed"], json!([]));
        assert_eq!(delta["reason"], event["verification"]["reason"]);
        assert_eq!(event["scenarios"].as_array().unwrap().len(), 2);
    }
}
