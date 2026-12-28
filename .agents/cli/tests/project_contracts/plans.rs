use super::*;
fn init(r: &Path) {
    git(r, &["init", "-qb", "main"]);
    put(r,"package.json",&json!({"name":"broccoli-product","scripts":{"check:project":"node .agents/scripts/check-runner.mjs product check","check:ci:project":"pnpm check:project && node .agents/scripts/check-runner.mjs product ci","check:ci":"node .agents/scripts/preflight.mjs --run check:ci:project"}}).to_string());
}
fn commit(r: &Path, message: &str) {
    git(r, &["add", "."]);
    git(r, &["commit", "-qm", message]);
}
fn plan(r: &Path, s: &V, full: bool) -> V {
    js(
        "const {planFor}=await import('./.agents/scripts/verification-plan.mjs');return planFor(input.state,input.root,input.full)",
        json!({"root":r,"state":s,"full":full}),
    )
}
fn paths(r: &Path, s: &V) -> V {
    js(
        "const {changedPaths}=await import('./.agents/scripts/verification-plan.mjs');return changedPaths(input.root,input.state.verificationBase,input.state)?.sort()",
        json!({"root":r,"state":s}),
    )
}
#[test]
fn diff_accounts_for_task_commits_moves_index_and_working_files() {
    let t = tempdir().unwrap();
    let r = t.path();
    init(r);
    put(r, "Cargo.lock", "data");
    commit(r, "baseline");
    let base = git(r, &["rev-parse", "HEAD"]);
    let state = json!({"change":"docs","verificationBase":base});
    let mut web = state.clone();
    web["scope"] = json!(["web", "ui"]);
    let missing = || plan(r, &web, false)["missingImplementation"].clone();
    assert_eq!(missing(), true);
    put(r, "docs/screenshot.png", "data");
    assert_eq!(missing(), true);
    fs::remove_file(r.join("docs/screenshot.png")).unwrap();
    put(r, "README.md", "data");
    assert_eq!(missing(), true);
    assert_eq!(plan(r, &state, false)["missingImplementation"], false);
    assert_eq!(
        plan(r, &json!({"change":"docs","scope":["web","ui"]}), false)["missingImplementation"],
        false
    );
    assert_eq!(plan(r, &state, false)["level"], "focused");
    assert_eq!(plan(r, &state, true)["level"], "full");
    for s in [
        json!({"change":"docs","verificationBase":base,"roles":["release"]}),
        json!({"change":"docs","verificationBase":base,"scope":["api"]}),
        json!({"change":"legacy"}),
    ] {
        assert_eq!(plan(r, &s, false)["level"], "full");
    }
    put(r, "apps/example.ts", "data");
    let mut docs = state.clone();
    docs["scenarios"] = json!([]);
    docs["implementationBaseline"] = js(
        "return (await import('./.agents/scripts/verification-plan.mjs')).implementationBaseline(...input)",
        json!([r, base]),
    );
    put(r, "README.md", "New notes");
    assert!(plan(r, &docs, false).get("scenarios").is_none());
    put(r, "apps/example.ts", "New behavior");
    assert_eq!(plan(r, &docs, false)["scenarios"], json!([]));
    assert!(plan(r, &state, false).get("scenarios").is_none());
    fs::remove_file(r.join("apps/example.ts")).unwrap();
    put(r, "Cargo.lock", "temporary edit");
    git(r, &["add", "Cargo.lock"]);
    put(r, "Cargo.lock", "data");
    assert_eq!(missing(), true);
    git(r, &["restore", "--staged", "Cargo.lock"]);
    fs::remove_file(r.join("README.md")).unwrap();
    git(r, &["mv", "Cargo.lock", "README.md"]);
    assert_eq!(missing(), false);
    commit(r, "move");
    put(r, "staged", "data");
    git(r, &["add", "."]);
    put(r, "new file", "data");
    fs::remove_file(r.join("README.md")).unwrap();
    assert_eq!(
        paths(r, &state),
        json!(["Cargo.lock", "README.md", "new file", "staged"])
    );
    assert_eq!(paths(r, &json!({"verificationBase":"missing"})), V::Null);
}
mod adaptive_execution {
    use super::*;
    fn stack(root: &Path, file: &str, merge: bool) -> V {
        init(root);
        for f in [".agents/workflows", ".agents/stages", ".codex/agents"] {
            copy(root, f)
        }
        commit(root, "initial");
        let base = git(root, &["rev-parse", "HEAD"]);
        let state = js(
            "const {adapt}=await import('./.agents/scripts/adaptive-runtime.mjs');adapt(input,process.cwd(),{});return input",
            json!({"verificationBase":base,"worktree":{"base":"refs/heads/main"},"inheritedPaths":{},"change":"demo","goal":"Fix README spelling","history":[],"route":"adaptive"}),
        );
        git(root, &["switch", "-qc", "task"]);
        put(root, file, "task");
        commit(root, "task");
        git(root, &["switch", "-q", "main"]);
        if merge {
            git(root, &["switch", "-qc", "upstream"]);
        }
        put(root, "permissions.js", "upstream");
        commit(root, "upstream");
        if merge {
            git(root, &["switch", "-q", "main"]);
            git(
                root,
                &["merge", "--no-ff", "-qm", "integrate upstream", "upstream"],
            );
        }
        git(root, &["switch", "-q", "task"]);
        git(root, &["rebase", "main"]);
        state
    }
    #[test]
    fn rebase_preserves_owned_scope_and_verifies_the_composed_change() {
        let t = tempdir().unwrap();
        let r = t.path();
        let mut s = stack(r, "component.js", false);
        s["scope"] = json!(["web"]);
        assert_eq!(paths(r, &s), json!(["component.js"]));
        let p = plan(r, &s, false);
        assert_eq!(p["level"], "full");
        assert_eq!(p["missingImplementation"], false);
        assert_eq!(p["files"], json!(["component.js", "permissions.js"]));
        put(r, "permissions.js", "overlap");
        git(r, &["add", "permissions.js"]);
        put(r, "component.js", "unstaged");
        put(r, "extra.js", "untracked");
        assert_eq!(
            paths(r, &s),
            json!(["component.js", "extra.js", "permissions.js"])
        );
        for args in [
            ["restore", "--staged", "permissions.js"],
            ["rm", "-f", "permissions.js"],
        ] {
            git(r, &args);
            assert!(
                paths(r, &s)
                    .as_array()
                    .unwrap()
                    .contains(&json!("permissions.js"))
            );
        }
        assert_eq!(plan(r, &s, false)["level"], "full");
    }
    #[test]
    fn rebase_excludes_changes_inherited_from_the_upstream_workflow() {
        let t = tempdir().unwrap();
        let r = t.path();
        let s = stack(r, "README.md", true);
        assert_eq!(paths(r, &s), json!(["README.md"]));
        assert_eq!(
            js(
                "return (await import('./.agents/scripts/adaptive-runtime.mjs')).adapt(...input)",
                json!([s, r])
            ),
            false
        );
        let mut web = s.clone();
        web["scope"] = json!(["web"]);
        assert_eq!(plan(r, &web, false)["missingImplementation"], true);
        assert_eq!(plan(r, &s, false)["level"], "full");
        git(r, &["switch", "-q", "main"]);
        git(r, &["commit", "--allow-empty", "-qm", "next"]);
        git(r, &["switch", "-q", "task"]);
        assert_eq!(paths(r, &s), json!(["README.md"]));
        git(r, &["branch", "-D", "main"]);
        assert!(
            paths(r, &s)
                .as_array()
                .unwrap()
                .contains(&json!("permissions.js"))
        );
        assert_eq!(plan(r, &s, false)["level"], "full");
    }
    #[test]
    fn task_merges_keep_conservative_scope_after_rebase() {
        let t = tempdir().unwrap();
        let r = t.path();
        let s = stack(r, "README.md", false);
        git(r, &["switch", "-qc", "side"]);
        git(r, &["commit", "--allow-empty", "-qm", "side"]);
        git(r, &["switch", "-q", "task"]);
        git(r, &["merge", "--no-ff", "-qm", "merge side", "side"]);
        assert!(
            paths(r, &s)
                .as_array()
                .unwrap()
                .contains(&json!("permissions.js"))
        );
        assert_eq!(plan(r, &s, false)["level"], "full");
    }
}
mod dependency_build_stores {
    use super::*;
    fn call(method: &str, args: V) -> V {
        js(
            "const stores=await import('./scripts/verification-stores.mjs');return stores[input.method](...input.args)",
            json!({"method":method,"args":args}),
        )
    }
    fn key(tool: &str, lock: &str) -> V {
        call("storeKey", json!([[tool], lock]))
    }
    fn snapshot(r: &Path) -> V {
        put(r, "seed", "locked input");
        json!({"path":r.join("seed"),"key":key("tool 1","lock")})
    }
    #[test]
    fn compare_cold_and_restored_stores_with_output_parity() {
        let t = tempdir().unwrap();
        let r = t.path();
        let snapshot = snapshot(r);
        let cold = r.join("cold");
        let restored = r.join("restored");
        put(&cold, "bundle.js", "locked input");
        assert_eq!(
            call(
                "restoreStore",
                json!([snapshot, snapshot["key"], restored.join("bundle.js")])
            ),
            true
        );
        let evidence = |dir: &Path, time: &str| json!({"status":"passed","tests":call("testEvidence",json!([format!("✔ health ({time}ms)")])),"bundle":call("bundleEvidence",json!([dir]))});
        let baseline = evidence(&cold, "2.4");
        let mut sample = evidence(&restored, "0.1");
        assert_eq!(
            call(
                "testEvidence",
                json!(["test health ... ok\ntest ignored ... ignored"])
            ),
            json!(["health"])
        );
        let parity = |v: &V| call("outputParity", json!([baseline, v]));
        assert_eq!(parity(&sample), true);
        assert_eq!(parity(&json!({"status":"unavailable"})), false);
        sample["tests"] = json!(["other test"]);
        assert_eq!(parity(&sample), false);
        put(&restored, "bundle.js", "changed");
        assert_eq!(parity(&evidence(&restored, "0.1")), false);
    }
    #[test]
    fn reject_incompatible_snapshots_and_isolate_parallel_workers() {
        let t = tempdir().unwrap();
        let r = t.path();
        let snap = snapshot(r);
        for k in [key("tool 1", "changed"), key("tool 2", "lock")] {
            assert_eq!(
                call("restoreStore", json!([snap, k, r.join("missing")])),
                false
            );
        }
        assert!(!r.join("missing").exists());
        std::thread::scope(|scope| {
            for name in ["one", "two"] {
                let snap = &snap;
                scope.spawn(move || {
                    assert_eq!(
                        call("restoreStore", json!([snap, snap["key"], r.join(name)])),
                        true
                    );
                    put(r, name, name);
                });
            }
        });
        for name in ["one", "two"] {
            assert_eq!(read(r, name), name)
        }
        assert_eq!(read(r, "seed"), "locked input");
    }
    #[test]
    fn missing_tools_report_both_unavailable_lanes() {
        let t = tempdir().unwrap();
        let r = t.path();
        let bin = r.join("bin");
        fs::create_dir(&bin).unwrap();
        fs::create_dir(r.join("cargo-home")).unwrap();
        let which = |tool: &str| {
            checked(
                Command::new("sh").args(["-c", "command -v \"$1\"", "sh", tool]),
                0,
            )
            .trim()
            .to_string()
        };
        for tool in ["git", "tar"] {
            std::os::unix::fs::symlink(which(tool), bin.join(tool)).unwrap();
        }
        checked(
            Command::new(which("node"))
                .current_dir(repo())
                .arg("scripts/verification-stores.mjs")
                .arg(r.join("report.json"))
                .env("PATH", bin)
                .env("CARGO_HOME", r.join("cargo-home")),
            1,
        );
        let report = json_file(r, "report.json");
        assert!(report["revision"].is_string());
        for name in ["pnpm", "cargo"] {
            let row = &report[name];
            assert_eq!(row["status"], "unavailable");
            assert!(
                row["error"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("spawnSync {name} ENOENT"))
            );
            assert_eq!(row["pairs"], json!([]));
        }
    }
}
