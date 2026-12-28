use crate::support::{git, observe, put};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};

struct Project {
    temp: tempfile::TempDir,
    pkg: Value,
}
impl Project {
    fn new(npm: bool) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let manager = if npm { "npm@11.16.0" } else { "pnpm@11.25.0" };
        let prefix = if npm { "" } else { "pnpm check:project && " };
        let pkg = json!({"packageManager":manager,"scripts":{
            "check:ci":"node .agents/scripts/preflight.mjs --run check:ci:project",
            "check:project":"node .agents/scripts/check-runner.mjs product check",
            "check:ci:project":format!("{prefix}node .agents/scripts/check-runner.mjs product ci"),
            "artifacts:validate":"validate","roadmap":"roadmap","plan":"plan","workflow":"workflow",
            "test":"test","lint":"lint","build":"build",
        }});
        put(temp.path(), "package.json", &pkg.to_string());
        fs::create_dir(temp.path().join(".broccoli")).unwrap();
        Self { temp, pkg }
    }
    fn root(&self) -> &Path {
        self.temp.path()
    }
    fn save(&self, profile: Value) {
        put(self.root(), ".broccoli/checks.json", &profile.to_string());
    }
    fn inspect(&self, operation: &str, args: Value) -> Value {
        observe(
            self.root(),
            r#"
            import {readFileSync} from 'node:fs';
            import {checkBatches,requiredFullChecks,validateChecks} from './.agents/scripts/check-inventory.mjs';
            import {standardProject} from './.agents/scripts/verification-plan.mjs';
            const {operation,args}=JSON.parse(readFileSync(0,'utf8'));
            const cwd=process.env.BROCCOLI_FIXTURE_ROOT;
            const call={
                full:()=>requiredFullChecks('product',cwd,{}),
                standard:()=>standardProject(args),
                validate:()=>validateChecks(cwd),
                batches:()=>checkBatches('product',args.mode,args.groups??[],cwd,args.env??{}).flat(2),
            };
            try {console.log(JSON.stringify(call[operation]()??null));}
            catch(e) {console.log(JSON.stringify({error:e.message}));}
        "#,
            json!({"operation":operation,"args":args}),
        )
    }
    fn optional_error(&self) -> Option<String> {
        self.inspect("validate", Value::Null)["error"]
            .as_str()
            .map(ToOwned::to_owned)
    }
    fn full(&self) -> Value {
        self.inspect("full", Value::Null)
    }
    fn batches(&self, mode: &str, groups: &[&str], env: Value) -> Value {
        self.inspect("batches", json!({"mode":mode,"groups":groups,"env":env}))
    }
}

#[test]
fn extend_generated_checks_without_replacing_core_gates() {
    let f = Project::new(false);
    let baseline = f.full();
    let original = baseline.as_array().unwrap();
    f.save(json!({"check":["lint"],"ci":["test"]}));
    assert!(f.optional_error().is_none());
    let increased = f.full();
    let inventory = increased.as_array().unwrap();
    assert_eq!(
        inventory
            .iter()
            .filter(|v| original.contains(v))
            .cloned()
            .collect::<Vec<_>>(),
        *original
    );
    assert_eq!(inventory.len(), original.len() + 2);
    for (mode, script) in [("check", "lint"), ("ci", "test")] {
        let steps = f.batches(mode, &[], json!({}));
        let last = steps.as_array().unwrap().last().unwrap();
        assert_eq!(last["file"], "pnpm");
        assert_eq!(last["args"], json!(["run", script]));
        assert!(inventory.contains(&last["name"]));
    }
    for profile in [
        json!({"check":["absent"]}),
        json!({"ci":["check:ci"]}),
        json!({"test":["lint"]}),
        json!({"check":["lint"],"ci":["lint"]}),
        json!({"ci":["--help"]}),
    ] {
        f.save(profile);
        assert!(f.optional_error().is_some());
    }
}

#[test]
fn resolve_npm_checks_from_project_data_only() {
    let f = Project::new(true);
    let profile = json!({
        "check":[[["lint"]]],"ci":[[["lint"],["test"]]],"focused":{"web":["build"]},
        "reporters":{"test":"vitest"},"requireUnset":["ONLY_FILE"],
    });
    f.save(profile.clone());
    assert_eq!(f.inspect("standard", f.pkg.clone()), "product");
    assert!(f.optional_error().is_none());
    assert_eq!(f.full(), json!(["Artifacts", "Roadmap", "lint", "test"]));
    assert!(
        f.batches("ci", &[], json!({"ONLY_FILE":"x"}))["error"]
            .as_str()
            .unwrap()
            .contains("unset")
    );
    assert!(
        f.batches("focused", &["web"], json!({}))
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "build")
    );
    for change in [
        json!({"ci":[]}),
        json!({"check":[[["unknown"]]]}),
        json!({"ci":[[["check:project"]]]}),
        json!({"quick":{"web":["missing"]}}),
        json!({"focused":{"typo":["lint"]}}),
        json!({"requireUnset":"A"}),
        json!({"reporters":{"lint":"unknown"}}),
        json!({"ignored":true}),
    ] {
        let mut data = profile.clone();
        data.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        f.save(data);
        assert!(f.optional_error().is_some());
    }
    f.save(profile.clone());
    let mut pkg = f.pkg.clone();
    pkg["broccoliChecks"] = profile;
    put(f.root(), "package.json", &pkg.to_string());
    assert!(f.optional_error().unwrap().contains("both"));
}

#[test]
fn reject_links_to_checks_outside_project() {
    let f = Project::new(false);
    symlink("../package.json", f.root().join(".broccoli/checks.json")).unwrap();
    assert!(f.optional_error().unwrap().contains("checks.json"));
    fs::remove_dir_all(f.root().join(".broccoli")).unwrap();
    symlink(std::env::temp_dir(), f.root().join(".broccoli")).unwrap();
    assert!(f.optional_error().unwrap().contains(".broccoli"));
}

#[test]
fn preserve_baseline_check_evidence_when_extension_drops_gate() {
    let f = Project::new(true);
    f.save(json!({"check":[[["lint"]]],"ci":[[["lint","test"]]]}));
    git(f.root(), &["init", "-q"]);
    git(f.root(), &["add", "package.json", ".broccoli/checks.json"]);
    git(f.root(), &["commit", "-qm", "fixture"]);
    let base = git(f.root(), &["rev-parse", "HEAD"]);
    f.save(json!({"check":[[["lint"]]],"ci":[[["lint"]]]}));
    put(
        f.root(),
        "npm",
        r#"#!/bin/sh
if [ "$*" = "ci --no-audit --no-fund" ]; then exit 0; fi
for name in Artifacts Roadmap lint; do
  echo "{\"name\":\"$name\",\"durationMs\":1,\"status\":\"passed\"}"
done > "$BROCCOLI_CHECK_TIMINGS_FILE"
"#,
    );
    fs::set_permissions(f.root().join("npm"), fs::Permissions::from_mode(0o755)).unwrap();
    let verify = || {
        observe(
            f.root(),
            r#"
        import {readFileSync} from 'node:fs';
        import {verifyCandidate} from './.agents/scripts/verify-candidate.mjs';
        const base=JSON.parse(readFileSync(0,'utf8'));
        const cwd=process.env.BROCCOLI_FIXTURE_ROOT;
        process.chdir(cwd);
        const env={...process.env,PATH:cwd+':'+process.env.PATH};
        const write=process.stdout.write;
        process.stdout.write=process.stderr.write.bind(process.stderr);
        let result;
        try {result=verifyCandidate({env,state:{verificationBase:base},revision:()=>'fixed',sha:'fixed'});}
        finally {process.stdout.write=write;}
        console.log(JSON.stringify(result));
    "#,
            json!(base),
        )
    };
    let result = verify();
    assert_eq!(result["kind"], "failed");
    assert!(
        result["detail"]
            .as_str()
            .unwrap()
            .contains("Missing passing CI results for test")
    );
    f.save(json!({"check":[[["lint"]]],"ci":[[["lint","test","build"]]]}));
    assert!(
        verify()["detail"]
            .as_str()
            .unwrap()
            .contains("Missing passing CI results for test, build")
    );
    fs::remove_file(f.root().join(".broccoli/checks.json")).unwrap();
    assert!(f.optional_error().unwrap().contains("Missing .broccoli"));
    assert_eq!(verify()["kind"], "failed");
}

#[test]
fn older_packages_use_managed_artifact_validator() {
    let node = observe(
        &std::env::temp_dir(),
        "console.log(JSON.stringify(process.execPath));",
        Value::Null,
    );
    for npm in [false, true] {
        let f = Project::new(npm);
        let mut pkg = f.pkg.clone();
        pkg["scripts"]
            .as_object_mut()
            .unwrap()
            .remove("artifacts:validate");
        pkg["scripts"]["spec:validate"] = json!("exit 1");
        put(f.root(), "package.json", &pkg.to_string());
        if npm {
            f.save(json!({"check":[[["lint"]]],"ci":[[["test"]]]}));
        }
        assert!(f.optional_error().is_none());
        for (mode, group) in [
            ("check", &[][..]),
            ("quick", &[][..]),
            ("focused", &["docs"][..]),
        ] {
            assert_eq!(
                f.batches(mode, group, json!({}))[0],
                json!({
                    "name":"Artifacts","file":node,"args":[".agents/scripts/artifacts.mjs","validate"],
                })
            );
        }
    }
}
