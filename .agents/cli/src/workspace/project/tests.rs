use super::*;

fn put(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    git(&root, &["init", "-q"]).unwrap();
    put(&root, ".gitignore", ".work/\n");
    put(&root, "package.json", r#"{"version":"0.8.0"}"#);
    put(&root, JS_RUNNER, "export default {};");
    put(
        &root,
        "ROADMAP.md",
        "# Roadmap\n\n## Now\n\n- `active` Current brief.\n\n## Next\n\n- `next` (after active) New brief.\n\n## Later\n\n## Ideas\n\n## Done\n",
    );
    put(&root, "tracked", "original\n");
    git(&root, &["add", "."]).unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "Initial",
        ],
    )
    .unwrap();
    (directory, root)
}

#[test]
fn preserves_legacy_identity_on_checkout_and_worktree() {
    let (_directory, root) = fixture();
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().canonicalize().unwrap().join("worker");
    git(
        &root,
        &[
            "worktree",
            "add",
            "--detach",
            work.to_str().unwrap(),
            "HEAD",
        ],
    )
    .unwrap();
    for root in [&root, &work] {
        let script = r#"
            const {execFileSync}=require("node:child_process");
            const {createHash}=require("node:crypto");
            const {lstatSync,realpathSync}=require("node:fs");
            const common=realpathSync(execFileSync("git",["rev-parse","--path-format=absolute","--git-common-dir"],{encoding:"utf8"}).trimEnd());
            const {dev,ino,birthtimeMs}=lstatSync(common);
            process.stdout.write(createHash("sha256").update(JSON.stringify([process.cwd(),common,dev,ino,birthtimeMs])).digest("hex"));
        "#;
        let output = Command::new("node")
            .current_dir(root)
            .args(["-e", script])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            identity(root).unwrap(),
            String::from_utf8(output.stdout).unwrap()
        );
    }
    assert_ne!(identity(&root).unwrap(), identity(&work).unwrap());
}

#[test]
fn projects_select_native_or_legacy_runner_and_keep_old_versions_viewable() {
    let (_directory, root) = fixture();
    let old = runner(&root, "start", "next", &["feature", "Goal"]).unwrap();
    assert_eq!(old.get_program(), "node");
    assert_eq!(project(&root).unwrap()["warning"], "");
    put(&root, "package.json", r#"{"version":"0.9.1"}"#);
    assert_eq!(
        project(&root).unwrap()["warning"],
        "Unsupported Broccoli version. Viewing only."
    );
    put(&root, NATIVE_MANIFEST, "[package]");
    put(&root, NATIVE_RUNNER, "#!/bin/sh\n");
    fs::remove_file(root.join(JS_RUNNER)).unwrap();
    let new = runner(&root, "start", "next", &["feature", "Goal"]).unwrap();
    assert_eq!(new.get_program(), "sh");
    assert!(new.get_args().eq([
        ".agents/cli/run.sh",
        "workflow",
        "start",
        "next",
        "feature",
        "Goal",
        "--worktree",
        "off"
    ]));
    let active = project(&root).unwrap();
    assert_eq!(active["warning"], "");
    assert_eq!(active["items"]["next"]["waiting"], json!(["active"]));

    put(&root, ".agents/VERSION", "0.10.0\n");
    assert_eq!(project(&root).unwrap()["warning"], "");
    put(&root, ".agents/VERSION", "0.11.0\n");
    assert_eq!(
        project(&root).unwrap()["warning"],
        "Unsupported Broccoli version. Viewing only."
    );

    put(&root, ".agents/VERSION", "0.10.0\n");
    fs::remove_file(root.join(NATIVE_RUNNER)).unwrap();
    assert_eq!(
        project(&root).unwrap()["warning"],
        "Unsupported Broccoli version. Viewing only."
    );
}

#[test]
fn revise_brief_checks_expected_text_and_keeps_dependencies() {
    let (_directory, root) = fixture();
    fs::create_dir(root.join(".work")).unwrap();
    let before = fs::read_to_string(root.join("ROADMAP.md")).unwrap();
    assert!(replace_brief(&root, "active", "Wrong brief", "Other").is_err());
    assert_eq!(fs::read_to_string(root.join("ROADMAP.md")).unwrap(), before);
    assert_eq!(
        replace_brief(&root, "active", "Current brief.", " Revised\r\noutcome ").unwrap(),
        "Revised outcome"
    );
    assert_eq!(
        fs::read_to_string(root.join("ROADMAP.md")).unwrap(),
        before.replace("Current brief.", "Revised outcome")
    );
    assert!(!root.join(".work/roadmap.lock").exists());
}

#[test]
fn worker_patch_preserves_user_index_and_excludes_roadmap() {
    let (_directory, root) = fixture();
    let index = fs::read(root.join(".git/index")).unwrap();
    let clean = fingerprint(&root).unwrap();
    put(&root, "tracked", "changed\n");
    put(&root, "new", "untracked\n");
    let patch = changes(&root, None).unwrap();
    assert!(patch.contains("+changed"));
    assert!(patch.contains("+untracked"));
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    assert_ne!(fingerprint(&root).unwrap(), clean);
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path().canonicalize().unwrap().join("worker");
    let isolated = isolate(&root, &work).unwrap();
    assert_eq!(fs::read_to_string(work.join("new")).unwrap(), "untracked\n");
    assert!(changes(&work, Some(&isolated)).unwrap().is_empty());
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
}

#[test]
fn task_reads_reject_symlinks_and_outside_ids() {
    let (_directory, root) = fixture();
    put(
        &root,
        ".work/real.yaml",
        "version: 1\nchange: real\nhistory: []\n",
    );
    std::os::unix::fs::symlink("real.yaml", root.join(".work/link.yaml")).unwrap();
    assert_eq!(task_file(&root, "real").unwrap()["change"], "real");
    assert!(task_file(&root, "link").is_err());
    assert!(task_file(&root, "../real").is_err());
}
