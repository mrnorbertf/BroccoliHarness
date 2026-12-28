use crate::common::{put, read, repo};
use regex::Regex;
use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::tempdir;

fn wizard(root: &Path, args: &[&str], input: &str, expected: i32) -> String {
    let mut child = Command::new(crate::common::binary())
        .current_dir(root)
        .arg("generator")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    thread::scope(|scope| {
        let out = scope.spawn(|| {
            let mut text = String::new();
            stdout.read_to_string(&mut text).unwrap();
            text
        });
        let err = scope.spawn(|| {
            let mut text = String::new();
            stderr.read_to_string(&mut text).unwrap();
            text
        });
        // The in-memory wizard answers are short enough to fit in the pipe.
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("generator {args:?} timed out");
            }
            thread::sleep(Duration::from_millis(10));
        };
        let text = out.join().unwrap();
        let errors = err.join().unwrap();
        assert_eq!(status.code(), Some(expected), "{args:?}\n{errors}{text}");
        text
    })
}

fn assert_match(text: &str, pattern: &str, should_match: bool) {
    assert_eq!(
        Regex::new(pattern).unwrap().is_match(text),
        should_match,
        "{pattern:?}\n{text}"
    );
}

#[test]
fn roadmap_starts_with_a_product_scenario_independently_of_harness_history() {
    let root = tempdir().unwrap();
    let config = repo().join("examples/reading-list.yaml");
    wizard(
        root.path(),
        &["create", "--config", config.to_str().unwrap()],
        "",
        0,
    );
    let roadmap = read(root.path(), "reading-list/ROADMAP.md");
    assert!(roadmap.contains("reading-list"));
    assert_match(&roadmap, r"\bauth\b", true);
    assert!(roadmap.contains(".agents/skills/broccoli-roadmap/SKILL.md"));
    assert_match(
        &roadmap,
        r"## Now\s+## Next\s+- `first-scenario` [^\n]+\s+## Later\s+## Ideas\s+## Done\s*$",
        true,
    );
    assert_match(&roadmap, r"__\w+__|BroccoliHarness", false);
}

#[test]
fn suggest_and_init_offer_different_sites_by_product_without_a_network_call() {
    let root = tempdir().unwrap();
    let tasks = wizard(root.path(), &["suggest", "Team task planner"], "", 0);
    assert!(tasks.contains("linear.app"));
    assert_eq!(tasks.matches("https://www.shadcn.io/design/").count(), 3);
    let store = wizard(
        root.path(),
        &["init", "shop", "--brief", "Clothing shop"],
        "999\n\n",
        0,
    );
    assert!(store.contains("shopify.com"));
    assert!(!store.contains("linear.app"));
    assert!(!read(root.path(), "shop/broccoli.yaml").contains("design:"));
    assert_match(
        &read(root.path(), "shop/DESIGN.md"),
        r"(?m)^> Clothing shop$",
        true,
    );
    wizard(root.path(), &["init", "demo"], "Task planner\n", 1);
    assert!(!root.path().join("demo").exists());
}

#[test]
fn roadmap_keeps_the_scenario_without_copying_raw_input_when_the_site_is_skipped() {
    let root = tempdir().unwrap();
    wizard(
        root.path(),
        &["init", "shop", "--brief", "Clothing shop"],
        "\n",
        0,
    );
    assert_match(
        &read(root.path(), "shop/ROADMAP.md"),
        r"`first-scenario` .*Choosing a product",
        true,
    );
    wizard(
        root.path(),
        &["init", "work"],
        "Task planner PRIVATE_INPUT\n\n",
        0,
    );
    let roadmap = read(root.path(), "work/ROADMAP.md");
    assert_match(&roadmap, r"`first-scenario` .*Managing tasks", true);
    assert!(!roadmap.contains("PRIVATE_INPUT"));
}

#[test]
fn skipping_a_reference_keeps_the_escaped_brief_locally() {
    let root = tempdir().unwrap();
    wizard(
        root.path(),
        &["init", "demo"],
        "Tasks [family] <today> $&\n\n",
        0,
    );
    assert!(read(root.path(), "demo/DESIGN.md").contains(r"> Tasks \[family\] \<today\> $\&"));
    assert_match(
        &read(root.path(), "demo/broccoli.yaml"),
        r"Tasks|design:",
        false,
    );
    assert!(!root.path().join("demo/docs/design-reference.md").exists());
}

#[test]
fn invalid_selections_and_competing_inputs_leave_no_project() {
    let root = tempdir().unwrap();
    for flags in [
        &["../bad"][..],
        &["constructor"][..],
        &["linear", "--design-md", "local.md"][..],
    ] {
        let mut args = vec!["create", "demo", "--brief", "My tasks", "--reference"];
        args.extend(flags);
        wizard(root.path(), &args, "", 1);
        assert!(!root.path().join("demo").exists());
    }
}

#[test]
fn unavailable_design_files_fail_before_writing() {
    let root = tempdir().unwrap();
    put(root.path(), "empty.md", " ");
    std::fs::write(root.path().join("broken.md"), [35, 32, 255]).unwrap();
    put(root.path(), "private.txt", "private");
    std::os::unix::fs::symlink("private.txt", root.path().join("link.md")).unwrap();
    for file in [
        "missing.md",
        "empty.md",
        "private.txt",
        "link.md",
        "broken.md",
    ] {
        wizard(root.path(), &["create", "demo", "--design-md", file], "", 1);
        assert!(!root.path().join("demo").exists());
    }
}

#[test]
fn explicit_landing_intent_wins_and_one_word_descriptions_work_in_the_wizard() {
    let root = tempdir().unwrap();
    for brief in [
        "Fitness club landing page",
        "Designer portfolio",
        "Online school landing page",
    ] {
        assert!(wizard(root.path(), &["suggest", brief], "", 0).contains("Product introduction"));
    }
    assert!(wizard(root.path(), &["init", "demo"], "SaaS\n\n", 0).contains("Three directions"));
}
