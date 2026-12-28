use super::*;
use std::os::unix::fs::symlink;

#[test]
fn reverify_old_delivery_and_resume_existing_edits() {
    let (_temp, root) = project();
    let runtime = root.join(".agents/scripts/workflow.mjs");
    put(
        &root,
        "package.json",
        r#"{"private":true,"scripts":{"check:ci":"node ci.mjs"}}"#,
    );
    put(&root, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
    fs::remove_file(root.join("pnpm-lock.yaml")).unwrap();
    put(
        &root,
        "ci.mjs",
        r#"
        import {strictEqual} from 'node:assert';
        import {existsSync,readFileSync} from 'node:fs';
        strictEqual(readFileSync('task.txt','utf8'),'verified');
        strictEqual(existsSync('other.txt'),false);
    "#,
    );
    git(&root, &["init", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "Fixture"]);
    symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    let run = |args: &[&str], status| {
        checked(
            Command::new("node")
                .arg(&runtime)
                .args(args)
                .current_dir(&root),
            status,
        )
    };
    let save = |id: &str, fields: V| {
        let mut checkpoint = json!({"version":1,"mode":"solo","route":"bugfix","history":[],"revision":"previous","change":id});
        checkpoint
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        put(&root, &format!(".work/{id}.yaml"), &checkpoint.to_string());
    };
    save(
        "old",
        json!({"status":"done","stage":"deliver","worktree":{"base":"refs/heads/main","attempt":1,"token":"old"}}),
    );
    save(
        "research",
        json!({"status":"done","stage":"findings","route":"research"}),
    );
    let roadmap =
        read(&root, "ROADMAP.md").replace("## Done", "## Done\n\n- `research` Old findings");
    put(&root, "ROADMAP.md", &roadmap);
    save(
        "interface",
        json!({"status":"done","stage":"deliver","scope":["ui"]}),
    );
    run(&["start", "draft", "bugfix", "Recover interrupted work"], 0);
    run(&["block", "draft", "Missing prerequisite"], 0);
    put(&root, ".work/trees/draft/draft.txt", "unsaved changes");
    let old = read(&root, ".work/draft.yaml").replace("acceptanceVersion: 1\n", "");
    put(&root, ".work/draft.yaml", &old);
    run(&["start", "current", "bugfix", "Current protocol"], 0);
    save(
        "notes",
        json!({"status":"done","stage":"findings","route":"research"}),
    );
    let debt: V = serde_json::from_str(&run(&["migrate"], 0)).unwrap();
    let ids = debt
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].clone())
        .collect::<Vec<_>>();
    assert_eq!(json!(ids), json!(["draft", "interface", "old", "research"]));
    run(&["migrate"], 1);
    run(&["reverify", "current", "Cannot demote new work"], 1);
    assert!(run(&["status", "old"], 0).contains("Legacy"));
    run(&["merge", "old"], 1);
    assert!(run(&["resume", "draft", "Prerequisite restored"], 0).contains("active diagnose"));
    assert_eq!(
        read(&root, ".work/trees/draft/draft.txt"),
        "unsaved changes"
    );
    assert!(
        run(&["reverify", "interface", "Missing visual evidence"], 0).contains("active design")
    );
    run(&["pass", "interface", "No visual plan"], 1);
    assert!(run(&["reverify", "old", "Recheck current outcome"], 0).contains("active verify"));
    assert_eq!(
        git(&root.join(".work/trees/old"), &["branch", "--show-current"]),
        "codex/old-2"
    );
    run(&["pass", "old", "Cannot skip verification"], 1);
    assert!(run(&["reverify", "research", "Update findings"], 0).contains("active findings"));
    assert!(
        regex::Regex::new(r"## Now\s+- `research`")
            .unwrap()
            .is_match(&read(&root, "ROADMAP.md"))
    );
    assert_eq!(
        serde_json::from_str::<V>(&run(&["debt"], 0)).unwrap(),
        json!([])
    );
    put(&root, ".work/trees/old/task.txt", "verified");
    run(&["verify", "old", "Fresh candidate passes"], 0);
    assert!(run(&["pass", "old", "Delivered after verification"], 0).contains("done deliver"));
    run(&["start", "another", "bugfix", "New work still starts"], 0);
}
