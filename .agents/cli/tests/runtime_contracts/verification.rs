use crate::support::{observe, repo};
use serde_json::json;

#[test]
fn javascript_planner_requires_reason_for_agent_override() {
    let error = observe(
        repo(),
        r#"
        import { plan } from './.agents/scripts/plan.mjs';
        let error;
        try { plan({goal: 'Fix concurrent writes', mode: 'solo', source: 'agent'}); }
        catch (e) { error = e.message; }
        console.log(JSON.stringify(error ?? null));
    "#,
        json!(null),
    );
    assert!(error.as_str().unwrap_or("").contains("--reason"), "{error}");
}

#[test]
fn separates_inherited_changes_from_task_risk() {
    use crate::support::{git, put};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q"]);
    put(root, "auth.js", "original");
    put(root, "package.json", &json!({"scripts": {
        "check:project": "node .agents/scripts/check-runner.mjs product check",
        "check:ci:project": "pnpm check:project && node .agents/scripts/check-runner.mjs product ci",
        "check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
    }}).to_string());
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "initial"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    put(root, "auth.js", "inherited");
    git(root, &["add", "."]);
    put(root, "other.js", "inherited");
    let state = observe(
        root,
        r#"
        import {readFileSync} from 'node:fs';
        import {inheritedPaths} from './.agents/scripts/verification-plan.mjs';
        const base = JSON.parse(readFileSync(0, 'utf8'));
        console.log(JSON.stringify({verificationBase: base, inheritedPaths: inheritedPaths(process.env.BROCCOLI_FIXTURE_ROOT, base), adaptive: {}}));
    "#,
        json!(base),
    );
    let check = |base: &str| {
        observe(
            root,
            r#"
        import {readFileSync} from 'node:fs';
        import {changedPaths, planFor} from './.agents/scripts/verification-plan.mjs';
        const {state, base} = JSON.parse(readFileSync(0, 'utf8'));
        const cwd = process.env.BROCCOLI_FIXTURE_ROOT;
        console.log(JSON.stringify({
            paths: changedPaths(cwd, base, state),
            plan: planFor(state, cwd),
            forced: planFor(state, cwd, true),
            web: planFor({...state, scope: ['web']}, cwd)
        }));
    "#,
            json!({"state":state, "base": base}),
        )
    };
    let initial = check(&base);
    assert_eq!(initial["paths"], json!([]));
    assert_eq!(initial["web"]["missingImplementation"], true);
    put(root, "README.md", "task");
    let doc = check(&base);
    assert_eq!(doc["paths"], json!(["README.md"]));
    assert_eq!(doc["plan"]["level"], "full");
    put(root, "auth.js", "candidate");
    let changed = check(&base);
    assert_eq!(changed["web"]["missingImplementation"], false);
    assert_eq!(changed["paths"], json!(["README.md", "auth.js"]));
    git(root, &["restore", "--staged", "--worktree", "auth.js"]);
    std::fs::remove_file(root.join("other.js")).unwrap();
    let restored = check(&base);
    assert_eq!(
        restored["paths"],
        json!(["README.md", "auth.js", "other.js"])
    );
    assert_eq!(restored["plan"]["level"], "focused");
    assert_eq!(restored["forced"]["level"], "full");
    assert!(check(&"0".repeat(40))["paths"].is_null());
    git(root, &["switch", "-qc", "upstream-test"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "upstream"]);
    let upstream = git(root, &["rev-parse", "HEAD"]);
    git(root, &["switch", "-q", "-"]);
    assert!(check(&upstream)["paths"].is_null());
    git(root, &["merge", "-q", "--no-ff", "-m", "merge", &upstream]);
    assert!(
        check(&base)["plan"]["reason"]
            .as_str()
            .unwrap()
            .contains("Merged")
    );
}
