use super::*;
const NPM: &str = include_str!("fixtures/npm.json");
#[test]
fn pinned_npm_toolchain_and_declared_gates() {
    let t = tempdir().unwrap();
    let r = t.path();
    put(r, "package.json", NPM);
    exec(r, "npm", "#!/bin/sh\necho 11.16.0\n");
    let inspect = || {
        js(
            r#"const {checkBatches,requiredFullChecks}=await import('./.agents/scripts/check-inventory.mjs');
 const {preflight}=await import('./.agents/scripts/preflight.mjs');
 const {standardProject}=await import('./.agents/scripts/verification-plan.mjs');
 const pkg=JSON.parse(readInput(input+'/package.json'));
 const full=env=>{try{return requiredFullChecks("product",input,env)}catch(e){return e.message}};
 return [standardProject(pkg),preflight({cwd:input,env:{PATH:input}}).problems,full({}),full({ONLY_FILE:"x"}),checkBatches("product","focused",["web","browser"],input,{}).slice(-2)]"#,
            json!(r),
        )
    };
    let out = inspect();
    assert_eq!(out[0], "product");
    assert_eq!(out[1], json!([]));
    assert_eq!(
        out[2],
        json!(["Artifacts", "Roadmap", "test", "build", "browser"])
    );
    assert!(out[3].as_str().unwrap().contains("unset"));
    assert_eq!(out[4][0][0][0]["name"], "build");
    assert_eq!(
        out[4][1][0][0],
        json!({"name":"browser","file":"npm","args":["run","browser","--"],"testRunner":"playwright"})
    );
    let mut pkg = json_file(r, "package.json");
    pkg["packageManager"] = json!("npm@11.15.0");
    pkg["broccoliChecks"]["ci"] = json!([[["unknown"]]]);
    put(r, "package.json", &pkg.to_string());
    let out = inspect();
    assert!(out[1][0].as_str().unwrap().contains("11.15.0"));
    assert!(out[2].as_str().unwrap().contains("Unknown npm check"));
}
#[test]
fn npm_verification_rejects_omitted_gates_after_frozen_install() {
    let t = tempdir().unwrap();
    let r = t.path();
    put(r, "package.json", NPM);
    git(r, &["init", "-q"]);
    git(r, &["add", "package.json"]);
    git(r, &["commit", "-qm", "test"]);
    let base = git(r, &["rev-parse", "HEAD"]);
    let mut pkg = json_file(r, "package.json");
    pkg["broccoliChecks"]["ci"] = json!([[["test"]]]);
    put(r, "package.json", &pkg.to_string());
    exec(r, "npm", include_str!("fixtures/npm.sh"));
    let out = js(
        r#"const {verifyCandidate}=await import('./.agents/scripts/verify-candidate.mjs');
 process.chdir(input.cwd);const steps=[];const result=verifyCandidate({env:{...process.env,PATH:input.cwd+':'+process.env.PATH},state:{verificationBase:input.base},steps,revision:()=>"fixed",sha:"fixed"});return {steps,result}"#,
        json!({"cwd":r,"base":base}),
    );
    assert_eq!(out["steps"][0]["name"], "Frozen install");
    assert_eq!(out["result"]["kind"], "failed");
    assert!(
        out["result"]["detail"]
            .as_str()
            .unwrap()
            .contains("build, browser")
    );
}
#[test]
fn rollback_preserves_bytes_and_concurrent_writes() {
    use sha2::{Digest, Sha256};
    let hash = |s: &str| json!(format!("{:x}", Sha256::digest(s)));
    for concurrent in [false, true] {
        let (_t, r) = project();
        let manifest = ".agents/managed.json";
        let mut before = json_file(&r, manifest);
        let files = [
            ".agents/workflows/feature.yaml",
            ".agents/scripts/retired.mjs",
        ];
        for file in files {
            put(&r, file, "previous release\n");
            before["files"][file] = hash(&read(&r, file));
        }
        let fault = if concurrent {
            r#"save(file,"concurrent");"#
        } else {
            before["version"] = json!("0.6.1");
            put(&r, ".agents/VERSION", "0.6.1\n");
            before["files"][".agents/VERSION"] = hash("0.6.1\n");
            r#"throw Error("Injected failure");"#
        };
        put(&r, manifest, &before.to_string());
        put(
            &r,
            "inject-failure.cjs",
            &format!(
                r#"const fs=require("node:fs"),save=fs.writeFileSync;
 fs.writeFileSync=(file,...args)=>{{if(require("node:path").basename(file)==="managed.json") {fault} return save(file,...args);}};
 require("node:module").syncBuiltinESMExports();"#
            ),
        );
        let failure = checked(
            Command::new("node")
                .current_dir(repo())
                .arg("--require")
                .arg(r.join("inject-failure.cjs"))
                .args(["scripts/broccoli.mjs", "upgrade"])
                .arg(&r),
            1,
        );
        for f in files {
            assert_eq!(read(&r, f), "previous release\n");
        }
        assert_eq!(r.join(".broccoli-upgrade").exists(), concurrent);
        if concurrent {
            assert!(failure.contains("Concurrent change"));
            assert_eq!(read(&r, manifest), "concurrent");
        } else {
            assert!(failure.contains("Injected failure"));
            assert_eq!(read(&r, manifest), before.to_string());
            assert_eq!(read(&r, ".agents/VERSION"), "0.6.1\n");
        }
    }
}
mod scenario_evidence {
    use super::*;
    #[test]
    fn named_tests_cover_the_change() {
        let t = tempdir().unwrap();
        let r = t.path();
        put(
            r,
            "tests/fixture.test.mjs",
            include_str!("fixtures/sample.mjs"),
        );
        put(r,"package.json",&json!({"name":"fixture","scripts":{"artifacts:validate":"node --version","workspace:test":"node --version","workspace:build":"node --version"}}).to_string());
        put(r, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        exec(
            r,
            "cargo",
            "#!/bin/sh\necho 'test sample::native_pass ... ok'\n",
        );
        let out = js(
            r#"const {runChecks}=await import('./.agents/scripts/check-runner.mjs');
 const {matchScenarios}=await import('./.agents/scripts/scenario-evidence.mjs');
 const steps=[];const ok=await runChecks({cwd:input,env:{...process.env,PATH:input+':'+process.env.PATH,BROCCOLI_SCENARIO_ID:'sample'},project:'harness',mode:'check',onStep:s=>steps.push(s)});
 return [ok,...['Rust tests','Harness tests'].map(name=>steps.find(s=>s.name===name)?.passedTests),...['sample','other'].map(id=>matchScenarios(id,['Native pass'],steps,[])[0].status)]"#,
            json!(r),
        );
        assert_eq!(
            out,
            json!([
                true,
                ["sample::native_pass"],
                ["[sample] Actual pass"],
                "passed",
                "missing"
            ])
        );
    }
}
#[test]
fn reject_reused_reviews_and_unobserved_verdicts() {
    let result = js(
        r#"const {validateRecord}=await import('./.agents/scripts/ui-review.mjs');
 const {design,observations}=await import('./tests/ui-fixture.mjs');
 const first=JSON.parse(design).surfaces[0];
 return [['design',{surfaces:[first,first]}],['verify',{...observations,surfaces:[]}]].map(([stage,record])=>{
 try{validateRecord(stage,JSON.stringify(record));return true}catch{return false}
 })"#,
        V::Null,
    );
    assert_eq!(result, json!([false, false]));
}

mod modular_checks {
    use super::*;

    const SUITES: [&str; 6] = [
        "test:module:cart:unit",
        "test:module:cart:contract",
        "test:module:cart:browser",
        "test:module:books:unit",
        "test:module:books:contract",
        "test:module:books:browser",
    ];

    fn fixture(npm: bool) -> tempfile::TempDir {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let mut pkg: V = serde_json::from_str(NPM).unwrap();
        for script in SUITES {
            pkg["scripts"][script] = json!("node suite.mjs");
        }
        if npm {
            pkg["broccoliChecks"]["ci"] = json!([[["build"]], [SUITES]]);
        } else {
            pkg["packageManager"] = json!("pnpm@11.25.0");
            pkg.as_object_mut().unwrap().remove("broccoliChecks");
            put(
                root,
                ".broccoli/checks.json",
                &json!({"check": &SUITES[..2],"ci": &SUITES[2..]}).to_string(),
            );
        }
        put(root, "package.json", &pkg.to_string());
        exec(
            root,
            if npm { "npm" } else { "pnpm" },
            r#"#!/bin/sh
set -eu
echo "$2" >> calls
case "$2" in
  test:module:*)
    test -d "$BROCCOLI_FIXTURE_DIR"
    echo "$BROCCOLI_FIXTURE_DIR" >> paths
    mkdir "$BROCCOLI_FIXTURE_DIR/state"
    test "$2" != "$FAIL_SCRIPT"
    ;;
esac
"#,
        );
        dir
    }

    fn run(root: &Path, js: bool, args: &[&str], failure: &str, status: i32) -> Vec<String> {
        capture(root, js, args, failure, status).0
    }

    fn capture(
        root: &Path,
        js: bool,
        args: &[&str],
        failure: &str,
        status: i32,
    ) -> (Vec<String>, String) {
        let mut cmd = if js {
            let mut node = Command::new("node");
            node.arg(repo().join(".agents/scripts/check-runner.mjs"));
            node
        } else {
            let mut cli = Command::new(binary());
            cli.arg("check-runner");
            cli
        };
        put(root, "calls", "");
        put(root, "paths", "");
        let output = checked(
            cmd.current_dir(root)
                .arg("product")
                .args(args)
                .env("FAIL_SCRIPT", failure)
                .env_remove("BROCCOLI_CHECK_TIMINGS_FILE")
                .env_remove("BROCCOLI_SCENARIO_ID")
                .env(
                    "PATH",
                    format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
                ),
            status,
        );
        let paths = read(root, "paths");
        for path in paths.lines() {
            assert!(!Path::new(path).exists(), "Leaked {path}");
        }
        (
            read(root, "calls").lines().map(String::from).collect(),
            output,
        )
    }

    #[test]
    fn skip_unrelated_builds() {
        for js in [false, true] {
            let dir = fixture(false);
            for script in &SUITES[..3] {
                let kind = script.rsplit(':').next().unwrap();
                assert_eq!(
                    run(dir.path(), js, &["module", "cart", kind], "", 0),
                    [*script]
                );
            }
            for args in [
                vec!["module", "missing"],
                vec!["module", "cart", "invalid"],
                vec!["module"],
            ] {
                assert!(run(dir.path(), js, &args, "", 1).is_empty());
            }
        }
    }

    #[test]
    fn isolate_module_fixtures() {
        for js in [false, true] {
            let dir = fixture(true);
            let root = dir.path();
            assert_eq!(
                run(root, js, &["module", "cart"], SUITES[1], 1),
                SUITES[..2]
            );
            let mut paths = read(root, "paths");
            assert_eq!(run(root, js, &["module", "cart"], "", 0), SUITES[..3]);
            paths.push_str(&read(root, "paths"));
            assert_eq!(
                paths
                    .lines()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                5
            );
        }
    }

    #[test]
    fn cover_the_combined_inventory() {
        for js in [false, true] {
            let dir = fixture(true);
            let root = dir.path();
            let combined = run(root, js, &["module", "--all"], "", 0);
            assert_eq!(combined, SUITES);
            let full = run(root, js, &["ci"], "", 0);
            assert!(full.iter().any(|s| s == "build"));
            assert_eq!(
                full.into_iter()
                    .filter(|s| s.starts_with("test:module:"))
                    .collect::<Vec<_>>(),
                combined
            );
            let mut pkg = json_file(root, "package.json");
            pkg["broccoliChecks"]["ci"] = json!([[[&SUITES[0]]]]);
            put(root, "package.json", &pkg.to_string());
            assert!(run(root, js, &["module", "--all"], "", 1).is_empty());
        }
    }

    mod affected_tests {
        use super::*;

        const STEPS: [&str; 4] = [
            "test:module:model:unit",
            "test:module:cart:contract",
            "test:module:checkout:browser",
            "test:module:search:unit",
        ];

        fn project(npm: bool) -> (tempfile::TempDir, String) {
            let dir = fixture(npm);
            let root = dir.path();
            let mut pkg = json_file(root, "package.json");
            let scripts = pkg["scripts"].as_object_mut().unwrap();
            scripts.retain(|s, _| !s.starts_with("test:module:"));
            for step in STEPS {
                scripts.insert(step.into(), json!("node suite.mjs"));
            }
            pkg["broccoliImpact"] = json!({
                "model":{"paths":["model/"],"dependsOn":[]},
                "cart":{"paths":["cart/","shared.json"],"dependsOn":["model"]},
                "checkout":{"paths":["checkout/"],"dependsOn":["cart"]},
                "search":{"paths":["search/","shared.json"],"dependsOn":[]}
            });
            if npm {
                pkg["broccoliChecks"]["ci"] = json!([[["build"]], [STEPS]]);
            } else {
                put(
                    root,
                    ".broccoli/checks.json",
                    &json!({"check": &STEPS[..2],"ci": &STEPS[2..]}).to_string(),
                );
            }
            put(root, "package.json", &pkg.to_string());
            put(root, ".gitignore", "/calls\n/paths\n");
            for file in ["model/a", "checkout/a", "shared.json", "search/a"] {
                put(root, file, "original");
            }
            git(root, &["init", "-q"]);
            git(root, &["add", "."]);
            git(root, &["commit", "-qm", "base"]);
            let base = git(root, &["rev-parse", "HEAD"]);
            (dir, base)
        }

        #[test]
        fn select_transitive_consumers() {
            for js in [false, true] {
                let (dir, base) = project(true);
                let root = dir.path();
                put(root, "model/a", "break downstream");
                git(root, &["commit", "-qam", "edit"]);
                let (calls, log) = capture(root, js, &["affected", &base], STEPS[2], 1);
                assert_eq!(calls, STEPS[..3]);
                assert!(
                    log.contains("Affected")
                        && log.contains("model/a")
                        && log.contains("checkout")
                        && log.contains("cart"),
                    "{log}"
                );
                let full = run(root, js, &["ci"], STEPS[2], 1);
                assert!(full.ends_with(&calls));
                assert!(full.iter().any(|name| name == "build"));
            }
        }

        #[test]
        fn cover_shared_contracts_and_deletions() {
            for js in [false, true] {
                for npm in [false, true] {
                    let (dir, base) = project(npm);
                    let root = dir.path();
                    let args = ["affected", &base];
                    put(root, "shared.json", "only shared");
                    assert_eq!(run(root, js, &args, "", 0), STEPS[1..]);
                    put(root, "shared.json", "original");
                    fs::remove_file(root.join("search/a")).unwrap();
                    assert_eq!(run(root, js, &args, "", 0), STEPS[3..]);
                    put(root, "checkout/new", "original");
                    git(root, &["add", "-A"]);
                    assert_eq!(run(root, js, &args, "", 0), STEPS[2..]);
                    put(root, "shared.json", "changed");
                    assert_eq!(run(root, js, &args, "", 0), STEPS[1..]);
                    put(root, "model/new", "untracked");
                    assert_eq!(run(root, js, &args, "", 0), STEPS);
                }
            }
        }

        #[test]
        fn fall_back_to_full_ci() {
            for js in [false, true] {
                let (dir, base) = project(true);
                let root = dir.path();
                let mut invalid = json_file(root, "package.json");
                invalid["broccoliChecks"]["check"] = json!([]);
                put(root, "package.json", &invalid.to_string());
                assert!(run(root, js, &["affected", &base], "", 1).is_empty());
                git(root, &["restore", "package.json"]);
                let mut full = run(root, js, &["ci"], "", 0);
                full.sort();
                let fallback = |reference: &str| {
                    let (mut calls, log) = capture(root, js, &["affected", reference], "", 0);
                    calls.sort();
                    assert_eq!(calls, full);
                    assert!(log.contains("Full CI"), "{log}");
                };
                fallback(&base);
                put(root, "unknown", "unowned");
                fallback(&base);
                fs::remove_file(root.join("unknown")).unwrap();
                put(root, "model/a", "changed");
                fallback(&"0".repeat(base.len()));
                let mut pkg = json_file(root, "package.json");
                pkg["broccoliImpact"]["cart"]["dependsOn"] = json!(["missing"]);
                put(root, "package.json", &pkg.to_string());
                git(root, &["commit", "-qm", "bad graph", "package.json"]);
                fallback(&git(root, &["rev-parse", "HEAD"]));
                pkg.as_object_mut().unwrap().remove("broccoliImpact");
                put(root, "package.json", &pkg.to_string());
                git(root, &["commit", "-qm", "no graph", "package.json"]);
                fallback(&git(root, &["rev-parse", "HEAD"]));
                assert!(
                    run(root, js, &["affected", &base], STEPS[0], 1)
                        .last()
                        .is_some_and(|s| s == STEPS[0])
                );
            }
        }
    }
}
