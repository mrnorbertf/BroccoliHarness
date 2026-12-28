#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::{TempDir, tempdir};

fn fixture() -> TempDir {
    let root = tempdir().unwrap();
    fs::create_dir(root.path().join(".work")).unwrap();
    root
}

fn run(root: &Path, args: &[&str], status: i32) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_broccoli"))
        .arg("feedback")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    let output = String::from_utf8([result.stdout, result.stderr].concat()).unwrap();
    assert_eq!(result.status.code(), Some(status), "{args:?}: {output}");
    output
}

fn cli(root: &Path, args: &[&str]) -> String {
    run(root, args, 0)
}

fn path(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn read(file: impl AsRef<Path>) -> String {
    fs::read_to_string(file).unwrap()
}

fn stored(root: &Path, slot: u8) -> PathBuf {
    root.join(format!(".work/feedback-imports/{slot}.json"))
}

fn export_file(root: &Path) -> PathBuf {
    root.join(".work/feedback-export.json")
}

fn journal(root: &Path) -> PathBuf {
    root.join(".work/feedback.jsonl")
}

fn group(signal: &str, stage: &str, events: u8) -> Value {
    json!({"signal":signal,"stage":stage,"events":events,"tasks":1})
}

fn snapshot(events: u8) -> Value {
    json!({"version":1,"tasks":1,"groups":[group("workflow.block", "discovery", events)]})
}

fn event(step: u8) -> Value {
    json!({"at":"2026-12-20T01:02:03.000Z","task":"secret-task","source":"workflow",
           "category":"friction","pattern":"workflow.block","stage":"discovery","step":step})
}

fn local_event() -> String {
    let value = json!({"at":"2026-12-20T01:02:03.000Z","task":"receiver-local","source":"workflow",
                       "category":"success","pattern":"verify.passed","stage":"verify","step":1});
    format!("{value}\n")
}

fn write_events(root: &Path, events: &[Value]) {
    let content = events
        .iter()
        .map(|event| format!("{event}\n"))
        .collect::<String>();
    fs::write(journal(root), content).unwrap();
}

fn project(root: &Path, name: &str) -> PathBuf {
    let child = root.join(name);
    for dir in [".work", ".agents/scripts"] {
        fs::create_dir_all(child.join(dir)).unwrap();
    }
    fs::write(child.join(".agents/VERSION"), "0.3.1\n").unwrap();
    write_events(&child, &[event(1)]);
    child
}

fn entries(path: &Path) -> Vec<std::ffi::OsString> {
    let mut names = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn parsed(file: impl AsRef<Path>) -> Value {
    serde_json::from_str(&read(file)).unwrap()
}

fn excludes(output: &str, strings: &[&str]) {
    for forbidden in strings {
        assert!(
            !output.to_lowercase().contains(&forbidden.to_lowercase()),
            "Unexpected {forbidden:?} in {output}"
        );
    }
}

#[test]
fn collect_reads_each_connected_source_once_and_refreshes_its_snapshot() {
    let fixture = fixture();
    let root = fixture.path();
    let first = project(root, "secret-project");
    let second = project(root, "another project");
    let alias = root.join("alias");
    symlink(&first, &alias).unwrap();

    let mut note = event(1);
    note["source"] = json!("explicit");
    note["category"] = json!("correction");
    note["pattern"] = json!("secret.key");
    note["observation"] = json!("secret note");
    let mut synthetic = event(1);
    synthetic["source"] = json!("synthetic");
    write_events(&first, &[event(1), event(1), note, synthetic]);
    let private_log = read(journal(&first));
    fs::create_dir(first.join(".work/feedback-imports")).unwrap();
    fs::write(stored(&first, 1), snapshot(99).to_string()).unwrap();
    fs::write(
        first.join(".agents/scripts/feedback.mjs"),
        "throw new Error('source script executed');\n",
    )
    .unwrap();
    fs::write(
        first.join("package.json"),
        json!({"scripts":{"feedback":"node .agents/scripts/feedback.mjs"}}).to_string(),
    )
    .unwrap();
    let work_files = entries(&first.join(".work"));

    cli(root, &["connect", "secret-project"]);
    cli(root, &["connect", path(&alias)]);
    if root.join("SECRET-PROJECT").exists() {
        cli(root, &["connect", "SECRET-PROJECT"]);
    }
    cli(root, &["connect", path(&second)]);
    assert!(cli(root, &["list"]).contains("secret-project"));
    excludes(
        &cli(root, &["collect"]),
        &["secret", "another project", "source script executed"],
    );

    let slot1 = read(stored(root, 1));
    let slot2 = read(stored(root, 2));
    excludes(
        &format!("{slot1}{slot2}"),
        &["secret", "another project", "2026"],
    );
    assert_eq!(
        parsed(stored(root, 1)),
        json!({"version":1,"tasks":1,"groups":[
            group("note.correction", "all", 1), group("workflow.block", "discovery", 1)
        ]})
    );
    assert_eq!(parsed(stored(root, 2)), snapshot(1));
    assert!(!stored(root, 3).exists());
    assert!(cli(root, &["review"]).contains("2 slots · workflow.block"));
    assert_eq!(read(journal(&first)), private_log);
    assert_eq!(entries(&first.join(".work")), work_files);

    cli(root, &["collect"]);
    assert_eq!(read(stored(root, 1)), slot1);
    assert_eq!(read(stored(root, 2)), slot2);
    write_events(&second, &[event(1), event(2)]);
    cli(root, &["collect"]);
    assert_eq!(read(stored(root, 1)), slot1);
    assert_eq!(parsed(stored(root, 2)), snapshot(2));
    assert!(!journal(root).exists());
}

#[test]
fn collect_preserves_manual_slots_and_keeps_collecting_after_one_source_breaks() {
    let fixture = fixture();
    let root = fixture.path();
    let first = project(root, "secret-project");
    let second = project(root, "remaining");
    let manual = root.join("manual.json");
    fs::write(&manual, snapshot(9).to_string()).unwrap();
    cli(root, &["import", path(&manual), "--slot", "1"]);
    let manual_before = read(stored(root, 1));
    cli(root, &["connect", path(&first)]);
    cli(root, &["connect", path(&second), "--slot", "4"]);
    cli(root, &["collect"]);
    let first_before = read(stored(root, 2));
    run(root, &["import", path(&manual), "--slot", "2"], 1);
    assert_eq!(read(stored(root, 2)), first_before);

    fs::write(journal(&first), format!("{}\n{{\"secret note\":", event(2))).unwrap();
    write_events(&second, &[event(1), event(2)]);
    let output = run(root, &["collect"], 1);
    assert!(output.to_lowercase().contains("slot 2"));
    excludes(&output, &["secret"]);
    assert_eq!(read(stored(root, 1)), manual_before);
    assert_eq!(read(stored(root, 2)), first_before);
    assert_eq!(parsed(stored(root, 4)), snapshot(2));

    fs::remove_file(journal(&first)).unwrap();
    run(root, &["collect"], 1);
    assert_eq!(read(stored(root, 2)), first_before);
    cli(root, &["disconnect", "2"]);
    assert!(!stored(root, 2).exists());
    cli(root, &["collect"]);
    assert!(!stored(root, 2).exists());
    assert_eq!(read(stored(root, 1)), manual_before);
    assert_eq!(parsed(stored(root, 4)), snapshot(2));
}

#[test]
fn collect_accepts_empty_registry_and_refuses_redirected_journal() {
    let fixture = fixture();
    let root = fixture.path();
    cli(root, &["collect"]);
    let first = project(root, "source");
    let second = project(root, "unconnected");
    cli(root, &["connect", path(&first)]);
    cli(root, &["collect"]);
    let previous = read(stored(root, 1));
    write_events(&second, &[event(1), event(2)]);
    fs::remove_file(journal(&first)).unwrap();
    symlink(journal(&second), journal(&first)).unwrap();
    run(root, &["collect"], 1);
    assert_eq!(read(stored(root, 1)), previous);
    assert!(!stored(root, 2).exists());
}

#[test]
fn collect_waits_for_first_event_without_creating_source_state() {
    let fixture = fixture();
    let root = fixture.path();
    let source = project(root, "source");
    fs::remove_dir_all(source.join(".work")).unwrap();
    cli(root, &["connect", path(&source)]);
    assert!(cli(root, &["collect"]).lines().any(|line| {
        let text = line.to_lowercase();
        text.contains("slot 1") && text.contains("waiting")
    }));
    assert!(!source.join(".work").exists());
    assert!(!stored(root, 1).exists());

    fs::create_dir(source.join(".work")).unwrap();
    write_events(&source, &[event(1)]);
    cli(root, &["collect"]);
    assert_eq!(parsed(stored(root, 1)), snapshot(1));
}

#[test]
fn collect_refuses_busy_or_invalid_registry_without_redirecting_refresh() {
    let fixture = fixture();
    let root = fixture.path();
    let source = project(root, "source");
    cli(root, &["connect", path(&source)]);
    cli(root, &["collect"]);
    let before = read(stored(root, 1));
    let registry = root.join(".work/feedback-projects.json");
    let lock = root.join(".work/feedback-projects.lock");
    fs::write(&lock, "other writer").unwrap();
    run(root, &["disconnect", "1"], 1);
    assert_eq!(read(&lock), "other writer");
    fs::remove_file(&lock).unwrap();
    fs::write(registry, r#"{"1":"secret-relative-path"}"#).unwrap();
    excludes(&run(root, &["collect"], 1), &["secret-relative-path"]);
    assert_eq!(read(stored(root, 1)), before);
    assert!(!lock.exists());
}

#[test]
fn export_contains_only_fixed_labels_and_distinct_task_counts() {
    let fixture = fixture();
    let root = fixture.path();
    let mut common = event(1);
    common["task"] = json!("private-task");
    common["version"] = json!("1.0.0-private");
    common["project"] = json!("/home/private/project");
    common["revision"] = json!("private-commit");
    let mut second = common.clone();
    second["step"] = json!(2);
    let mut other_stage = common.clone();
    other_stage["stage"] = json!("privatestage");
    let mut custom = other_stage.clone();
    custom["source"] = json!("explicit");
    custom["category"] = json!("correction");
    custom["observation"] = json!("Private note from a traceback");
    custom["pattern"] = json!("private.pattern");
    custom["task"] = json!("another-task");
    let mut synthetic = common.clone();
    synthetic["source"] = json!("synthetic");
    synthetic["task"] = json!("synthetic-task");
    write_events(
        root,
        &[
            common.clone(),
            common,
            second,
            other_stage,
            custom,
            synthetic,
        ],
    );
    cli(root, &["export"]);
    let file = export_file(root);
    let raw = read(&file);
    excludes(
        &raw,
        &["private", "another-task", "synthetic-task", "2026-12-20"],
    );
    assert_eq!(
        parsed(&file),
        json!({"version":1,"tasks":2,"groups":[
            group("note.correction", "all", 1),
            group("workflow.block", "discovery", 2),
            group("workflow.block", "other", 1)
        ]})
    );
    cli(root, &["export"]);
    assert_eq!(read(&file), raw);
}

#[test]
fn import_replaces_one_slot_and_never_reexports_imported_data() {
    let sender = fixture();
    let fixture = fixture();
    let root = fixture.path();
    let source = sender.path().join("transfer.json");
    let put = |slot| cli(root, &["import", path(&source), "--slot", slot]);
    let local = local_event();
    fs::write(journal(root), &local).unwrap();
    cli(root, &["export"]);
    let before = read(export_file(root));
    fs::write(&source, snapshot(1).to_string()).unwrap();
    put("1");
    let first_report = cli(root, &["report"]);
    assert!(first_report.contains("workflow.block"));
    put("1");
    assert_eq!(cli(root, &["report"]), first_report);
    put("2");
    let review = cli(root, &["review"]);
    assert!(review.contains("workflow.block") && review.contains("2 slots"));
    assert_eq!(read(stored(root, 1)), read(stored(root, 2)));
    fs::write(&source, snapshot(3).to_string()).unwrap();
    put("1");
    assert_eq!(parsed(stored(root, 1)), snapshot(3));
    assert_eq!(parsed(stored(root, 2)), snapshot(1));
    let report = cli(root, &["report"]);
    let line = report
        .lines()
        .find(|line| line.contains("workflow.block"))
        .unwrap();
    assert!(line.contains("4 events"), "{line}");
    assert_eq!(read(journal(root)), local);
    cli(root, &["export"]);
    assert_eq!(read(export_file(root)), before);
}

#[test]
fn report_and_review_skip_corrupt_slots_and_retain_good_counts() {
    let fixture = fixture();
    let root = fixture.path();
    let source = root.join("received.json");
    fs::write(&source, snapshot(3).to_string()).unwrap();
    cli(root, &["import", path(&source), "--slot", "1"]);
    fs::write(stored(root, 2), r#"{"private-value":"#).unwrap();

    for command in ["report", "review"] {
        let output = cli(root, &[command]);
        assert!(
            output.lines().any(|line| {
                let text = line.to_lowercase();
                (text.contains("skipped") || text.contains("invalid"))
                    && text.contains("slot")
                    && text.contains('2')
            }),
            "{output}"
        );
        excludes(&output, &["private-value"]);
        let line = output
            .lines()
            .find(|line| line.contains("workflow.block"))
            .unwrap();
        assert!(line.contains("3 events"), "{line}");
    }
}

#[test]
fn transfer_refuses_links_at_the_local_storage_boundary() {
    let fixture = fixture();
    let root = fixture.path();
    let outside = tempdir().unwrap();
    let source = outside.path().join("received.json");
    let original = snapshot(1).to_string();
    fs::write(&source, &original).unwrap();
    fs::write(journal(root), local_event()).unwrap();
    symlink(&source, export_file(root)).unwrap();
    run(root, &["export"], 1);
    assert_eq!(read(&source), original);
    symlink(outside.path(), root.join(".work/feedback-imports")).unwrap();
    run(root, &["import", path(&source), "--slot", "1"], 1);
    assert!(!outside.path().join("1.json").exists());
}
