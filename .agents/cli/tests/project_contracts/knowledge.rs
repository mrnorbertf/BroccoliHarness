use super::*;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::fs::symlink,
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Stdio},
};

const REGISTRY: &str = ".agents/skill-sources.yaml";
const MARKER: &str = "DO_NOT_RETAIN_FIXTURE";
const SKILL: &str = ".agents/skills/broccoli-axum-development/SKILL.md";
const REFERENCE: &str = ".agents/skills/broccoli-axum-development/references/invoice.md";

struct Planner {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Planner {
    fn start() -> Self {
        let mut child = Command::new("node")
            .current_dir(repo())
            .args([
                "--input-type=module",
                "-e",
                include_str!("fixtures/knowledge.mjs"),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let input = child.stdin.take();
        Self {
            child,
            input,
            output,
        }
    }

    fn request(&mut self, input: V) -> V {
        let writer = self.input.as_mut().unwrap();
        writeln!(writer, "{input}").unwrap();
        writer.flush().unwrap();
        let mut line = String::new();
        assert_ne!(
            self.output.read_line(&mut line).unwrap(),
            0,
            "Planner disconnected"
        );
        serde_json::from_str(&line).unwrap()
    }

    fn call(&mut self, request: V) -> V {
        let result = self.request(request);
        assert!(result["error"].is_null(), "{result}");
        result["value"].clone()
    }

    fn setup(&mut self) -> PathBuf {
        let root = PathBuf::from(self.call(json!({"op":"fixture"})).as_str().unwrap());
        put(&root, REFERENCE, "Invoice reference");
        put(&root, "src/AGENTS.md", "Invoice guide");
        put(&root, "src/invoice.rs", &"Invoice ".repeat(50));
        put(&root, "docs/invoice.md", "Invoice notes");
        put(&root, "docs/invoice-private.md", MARKER);
        put(&root, "docs/invoice-secretless.md", MARKER);
        put(
            &root,
            "docs/invoice-other.md",
            &format!("password={MARKER}"),
        );
        put(&root, ".work/feedback.jsonl", MARKER);
        put(&root, "tests/example.rs", "evidence");
        let hash = format!("{:x}", Sha256::digest(b"evidence"));
        let lessons = (0..5)
            .map(|i| {
                format!(
                    "- Reviewed lesson · api · Check invoice number {i} · tests/example.rs#L1 · {}",
                    &hash[..16]
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        put(&root, "docs/operations.md", &lessons);
        root
    }

    fn index(&mut self, root: &Path) -> V {
        self.call(json!({"op":"newIndex","root":root}))
    }

    fn plans(&mut self, index: &V, input: V) -> V {
        self.call(json!({"op":"compare","index":index,"input":input,"marker":MARKER}))
    }

    fn compare(&mut self, index: &V, input: V) -> (V, V) {
        let pair = self.plans(index, input);
        assert!(
            pair["expectedError"].is_null() && pair["actualError"].is_null(),
            "{pair}"
        );
        assert_eq!(pair["expected"], pair["actual"]);
        assert_eq!(pair["retainedMarker"], false);
        (pair["actual"].clone(), pair["entry"].clone())
    }
}

impl Drop for Planner {
    fn drop(&mut self) {
        self.input.take();
        if std::thread::panicking() {
            // Closing stdin allows the fixture to clean up before the child exits.
            let _ = self.child.wait();
        } else {
            assert!(self.child.wait().unwrap().success());
        }
    }
}

fn request(root: &Path) -> V {
    json!({"goal":"Add invoice","scope":"api","files":["src/invoice.rs"],"root":root})
}

fn list<'a>(object: &'a V, key: &str) -> &'a [V] {
    object[key].as_array().unwrap().as_slice()
}

fn source(plan: &V, key: &str, expected: &str) -> bool {
    list(plan, "sources")
        .iter()
        .any(|source| source[key] == expected)
}

fn reviewed(plan: &V) -> usize {
    list(plan, "sources")
        .iter()
        .filter(|source| {
            source["excerpt"]
                .as_str()
                .unwrap()
                .starts_with("- Reviewed")
        })
        .count()
}

#[test]
fn compare_knowledge_through_the_real_planner() {
    let mut planner = Planner::start();
    let root = planner.setup();
    let index = planner.index(&root);
    let (first, entry) = planner.compare(&index, request(&root));
    assert!(list(&first, "skills").contains(&json!(SKILL)));
    assert!(
        list(&first, "skills")
            .iter()
            .all(|p| !p.as_str().unwrap().contains("react"))
    );
    assert_eq!(reviewed(&first), 4);
    assert!(
        list(&first, "sources")
            .iter()
            .any(|source| source["excerpt"].as_str().unwrap().chars().count() == 240)
    );
    assert!(source(&first, "path", REFERENCE));
    assert!(!entry.is_null());
    let mut request_research = request(&root);
    request_research["goal"] = json!("Study invoice");
    request_research["route"] = json!("research");
    let (research, reused) = planner.compare(&index, request_research);
    assert_eq!(reused, entry);
    assert!(!list(&research, "skills").contains(&json!(SKILL)));
    for i in 0..12 {
        put(&root, &format!("docs/invoice-{i}.md"), "Invoice details");
    }
    assert_eq!(
        list(&planner.compare(&index, request(&root)).0, "sources").len(),
        10
    );
    let (ai, changed) = planner.compare(
        &index,
        json!({"root":root,"goal":"Add assistant","scope":"mcp"}),
    );
    assert!(ai["skills"][0].as_str().unwrap().contains("broccoli-ai"));
    assert_eq!(ai["stageSkills"]["deliver"], json!([]));
    assert_ne!(changed, entry);
    put(&root, "DESIGN.md", "Example design guide");
    assert!(source(
        &planner
            .compare(&index, json!({"root":root,"goal":"Add panel","scope":"ui"}))
            .0,
        "path",
        "DESIGN.md"
    ));
    let mut implicit = request(&root);
    implicit.as_object_mut().unwrap().remove("root");
    assert!(
        !list(
            &planner.call(json!({"op":"plan","input":implicit})),
            "skills"
        )
        .is_empty()
    );
}

#[test]
fn repeat_planning_after_project_or_access_changes() {
    let mut planner = Planner::start();
    let root = planner.setup();
    let index = planner.index(&root);
    let registry = read(&root, REGISTRY);
    let (_, first) = planner.compare(&index, request(&root));
    assert!(!first.is_null());
    put(&root, REFERENCE, "Invoice revised");
    put(&root, "src/AGENTS.md", "Invoice revised guide");
    put(&root, "tests/example.rs", "changed");
    let changed = planner.compare(&index, request(&root)).0;
    assert!(source(&changed, "excerpt", "Invoice revised"));
    assert_eq!(reviewed(&changed), 0);
    fs::remove_file(root.join(REFERENCE)).unwrap();
    fs::remove_file(root.join("src/AGENTS.md")).unwrap();
    assert!(!source(
        &planner.compare(&index, request(&root)).0,
        "path",
        REFERENCE
    ));
    put(&root, REFERENCE, "Invoice new");
    assert!(source(
        &planner.compare(&index, request(&root)).0,
        "path",
        REFERENCE
    ));
    fs::hard_link(root.join(REFERENCE), root.join("linked")).unwrap();
    assert!(!source(
        &planner.compare(&index, request(&root)).0,
        "path",
        REFERENCE
    ));
    fs::remove_file(root.join("linked")).unwrap();
    fs::remove_file(root.join(SKILL)).unwrap();
    symlink(root.join(REFERENCE), root.join(SKILL)).unwrap();
    let link = planner.compare(&index, request(&root));
    assert!(!list(&link.0, "skills").contains(&json!(SKILL)));
    assert_eq!(link.1, first);
    put(
        &root,
        REGISTRY,
        &format!(
            "{}\n# {MARKER}",
            registry.replace("broccoli-rust-patterns:", "broccoli-other:")
        ),
    );
    assert!(planner.compare(&index, request(&root)).1.is_null());
    put(&root, REGISTRY, &format!("{registry}\n# {MARKER}"));
    let edited = planner.compare(&index, request(&root)).1;
    assert!(!edited.is_null());
    assert_ne!(edited, first);
    planner.call(json!({"op":"commit","root":root}));
    assert_ne!(planner.compare(&index, request(&root)).1, edited);
    let other = planner.setup();
    assert!(planner.compare(&index, request(&other)).1.is_null());
    planner.compare(&index, request(&root));
    put(&root, REGISTRY, "skills: [");
    let malformed = planner.plans(&index, request(&root));
    assert!(malformed["expectedError"]["message"].is_string());
    assert!(malformed["actualError"]["message"].is_string());
    assert!(malformed["entry"].is_null());
    put(&root, REGISTRY, &registry);
    planner.compare(&index, request(&root));
    if unsafe { libc::geteuid() } != 0 {
        fs::set_permissions(root.join(REGISTRY), fs::Permissions::from_mode(0o000)).unwrap();
        let no_access = planner.plans(&index, request(&root));
        assert_eq!(no_access["actualError"]["code"], "EACCES");
        assert!(no_access["entry"].is_null());
        fs::set_permissions(root.join(REGISTRY), fs::Permissions::from_mode(0o600)).unwrap();
        planner.compare(&index, request(&root));
    }
    fs::remove_file(root.join(REGISTRY)).unwrap();
    let missing = planner.compare(&index, request(&root));
    assert_eq!(missing.0["skills"], json!([]));
    assert!(missing.1.is_null());
    symlink(root.join(REFERENCE), root.join(REGISTRY)).unwrap();
    assert!(planner.compare(&index, request(&root)).1.is_null());
    fs::remove_file(root.join(REGISTRY)).unwrap();
    put(&root, REGISTRY, &registry);
    fs::remove_dir_all(root.join(".git")).unwrap();
    assert!(planner.compare(&index, request(&root)).1.is_null());
}

#[test]
fn evaluate_adoption_with_reproducible_measurements() {
    let mut planner = Planner::start();
    let root = planner.setup();
    put(
        &root,
        REGISTRY,
        &format!("{}\n# {MARKER}", read(&root, REGISTRY)),
    );
    let report = planner.call(json!({"op":"benchmark","root":root,"input":3}));
    assert_eq!(list(&report, "samples").len(), 3);
    assert_eq!(report["parity"], true);
    assert!(!report.to_string().contains(MARKER));
}

#[test]
fn index_trust_stays_with_original_checkout_and_failed_plans_discard_entries() {
    let mut planner = Planner::start();
    let host = planner.setup();
    let first = planner.setup();
    let other = planner.setup();
    let root = host.join("checkout");
    let missing = planner.index(&root);
    symlink(&first, &root).unwrap();
    let input = request(&root);
    assert!(planner.compare(&missing, input.clone()).1.is_null());
    let index = planner.index(&root);
    assert!(!planner.compare(&index, input.clone()).1.is_null());
    let mut empty = input.clone();
    empty["goal"] = json!("");
    let error = planner.plans(&index, empty);
    assert!(
        error["actualError"]["message"]
            .as_str()
            .unwrap()
            .contains("Expected a goal")
    );
    assert!(error["entry"].is_null());
    planner.compare(&index, input.clone());
    if unsafe { libc::geteuid() } != 0 {
        let guide = first.join("docs/operations.md");
        fs::set_permissions(&guide, fs::Permissions::from_mode(0o000)).unwrap();
        let error = planner.plans(&index, input.clone());
        assert_eq!(error["actualError"]["code"], "EACCES");
        assert!(error["entry"].is_null());
        fs::set_permissions(&guide, fs::Permissions::from_mode(0o600)).unwrap();
        planner.compare(&index, input.clone());
    }
    fs::remove_file(&root).unwrap();
    symlink(&other, &root).unwrap();
    let sentinel = host.join("invoked");
    exec(
        &host,
        "git",
        &format!("#!/bin/sh\necho invoked > \"{}\"\n", sentinel.display()),
    );
    let variable = std::env::var("PATH").unwrap();
    planner
        .call(json!({"op":"environment","env":{"PATH":format!("{}:{variable}",host.display())}}));
    assert!(planner.compare(&index, input).1.is_null());
    assert!(!sentinel.exists());
    planner.call(json!({"op":"environment","env":{"PATH":variable}}));
}

#[test]
fn fixture_skips_nested_links_and_isolates_registry_writes_and_git_state() {
    let mut planner = Planner::start();
    let external = planner.setup();
    let source = planner.setup();
    let head_ref = read(&external, ".git/HEAD");
    let head = format!(".git/{}", head_ref.trim().strip_prefix("ref: ").unwrap());
    let before = read(&external, &head);
    let outside = external.join(REGISTRY);
    let original = read(&external, REGISTRY);
    symlink(&outside, source.join("docs/redirect.md")).unwrap();
    planner.call(json!({"op":"environment","env":{
        "GIT_DIR":external.join(".git"),"GIT_WORK_TREE":external,
        "GIT_INDEX_FILE":external.join("foreign-index")
    }}));
    let root = PathBuf::from(
        planner
            .call(json!({"op":"fixture","root":source}))
            .as_str()
            .unwrap(),
    );
    planner.call(json!({"op":"commit","root":root}));
    assert!(!root.join("docs/redirect.md").exists());
    assert_eq!(read(&external, &head), before);
    assert!(!external.join("foreign-index").exists());
    fs::remove_file(root.join(REGISTRY)).unwrap();
    symlink(&outside, root.join(REGISTRY)).unwrap();
    let benchmark = planner.request(json!({"op":"benchmark","root":root}));
    assert!(
        benchmark["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unsafe fixture registry")
    );
    assert_eq!(read(&external, REGISTRY), original);
    let fixture = planner.request(json!({"op":"fixture","root":root}));
    assert!(
        fixture["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unsafe fixture input")
    );
    fs::remove_dir_all(source.join(".agents")).unwrap();
    symlink(external.join(".agents"), source.join(".agents")).unwrap();
    let fixture = planner.request(json!({"op":"fixture","root":source}));
    assert!(
        fixture["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unsafe fixture input")
    );
}
