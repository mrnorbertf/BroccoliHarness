use crate::support::{git, observe, put};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

struct Project(tempfile::TempDir);
impl Project {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        git(temp.path(), &["init", "-b", "main"]);
        Self(temp)
    }
    fn root(&self) -> &Path {
        self.0.path()
    }
    fn put(&self, file: &str, body: &str) {
        put(self.root(), file, body);
    }
    fn configure(&self, manager: &str, checks: Value) {
        self.put(
            ".broccoli/adoption.json",
            &json!({"version":1,"manager":manager,"checks":checks}).to_string(),
        );
    }
    fn commit(&self) -> String {
        git(self.root(), &["add", "-A"]);
        git(self.root(), &["commit", "-m", "Candidate"]);
        git(self.root(), &["rev-parse", "HEAD"])
    }
    fn verify(&self, base: &str, baseline: Value) -> Value {
        observe(
            self.root(),
            r#"
            import { readFileSync } from 'node:fs';
            import { execFileSync } from 'node:child_process';
            import { preflight } from './.agents/scripts/preflight.mjs';
            import { verifyCandidate } from './.agents/scripts/verify-candidate.mjs';
            const {base,adoptionBaseline}=JSON.parse(readFileSync(0,'utf8'));
            const cwd=process.env.BROCCOLI_FIXTURE_ROOT;
            const pre=preflight({cwd});
            const revision=path=>execFileSync('git',['rev-parse','HEAD'],{cwd:path,encoding:'utf8'}).trim();
            process.chdir(cwd);
            const steps=[];
            const log=console.log, write=process.stdout.write;
            process.stdout.write=process.stderr.write.bind(process.stderr);
            let result;
            try {
                result=verifyCandidate({env:{...pre.env,BROCCOLI_SCENARIO_ID:'existing'},revision,sha:revision(cwd),
                    plan:{project:'adopted',level:'full'},state:{verificationBase:base,adoptionBaseline:adoptionBaseline??undefined},steps});
            } finally { process.stdout.write=write; }
            log(JSON.stringify({steps,result,problems:pre.problems}));
        "#,
            json!({"base":base,"adoptionBaseline":baseline}),
        )
    }
}

#[test]
fn adopted_native_tests_run_in_disposable_candidate_and_report_node_scenarios() {
    let f = Project::new();
    f.configure(
        "npm",
        json!([["npm", "run", "test"], ["npm", "run", "lint"]]),
    );
    f.put(
        "package.json",
        r#"{"scripts":{"test":"node --test smoke.test.mjs","lint":"node --check smoke.test.mjs"}}"#,
    );
    f.put(
        "smoke.test.mjs",
        r#"
        import { writeFileSync } from "node:fs";
        import { test } from "node:test";
        test("[existing] Saves a project", () => writeFileSync("created-in-test", "isolated"));
    "#,
    );
    let base = f.commit();
    let run = f.verify(&base, Value::Null);
    assert_eq!(run["problems"], json!([]));
    assert_eq!(run["result"]["kind"], "passed", "{run}");
    assert_eq!(run["result"]["isolated"], true);
    let step = run["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "npm run test")
        .unwrap();
    assert_eq!(step["passedTests"], json!(["[existing] Saves a project"]));
    assert!(!f.root().join("created-in-test").exists());
    f.configure("npm", json!([["npm", "run", "test"]]));
    f.commit();
    let result = f.verify(&base, Value::Null);
    assert!(
        result["result"]["detail"]
            .as_str()
            .unwrap_or("")
            .contains("removed or changed baseline adopted checks"),
        "{result}"
    );
}

#[test]
fn adopted_node_and_unittest_suites_cannot_pass_without_tests() {
    let f = Project::new();
    f.configure("npm", json!([["npm", "run", "test"]]));
    f.put(
        "package.json",
        r#"{"scripts":{"test":"node --test smoke.test.mjs"}}"#,
    );
    f.put("smoke.test.mjs", "// no declared Node tests");
    let base = f.commit();
    assert_eq!(f.verify(&base, Value::Null)["result"]["kind"], "failed");
    if Command::new("python3")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        f.configure("python", json!([["python3", "-m", "unittest", "discover"]]));
        let base = f.commit();
        assert_eq!(f.verify(&base, Value::Null)["result"]["kind"], "failed");
    }
}

#[test]
fn empty_or_invalid_adoption_profile_cannot_verify_silently() {
    let f = Project::new();
    f.configure("none", json!([]));
    let result = observe(
        f.root(),
        r#"
        import { readFileSync } from 'node:fs';
        import { join } from 'node:path';
        import { parseAdoption,preserveChecks } from './.agents/scripts/adopted.mjs';
        import { preflight } from './.agents/scripts/preflight.mjs';
        const cwd=process.env.BROCCOLI_FIXTURE_ROOT;
        const profile=parseAdoption(readFileSync(join(cwd,'.broccoli/adoption.json'),'utf8'));
        let shell, baseline;
        try { parseAdoption('{"version":1,"manager":"npm","checks":[["sh","-c","true"]]}'); } catch(e) { shell=e.message; }
        try { preserveChecks(profile); } catch(e) { baseline=e.message; }
        console.log(JSON.stringify({problems:preflight({cwd}).problems,shell,baseline}));
    "#,
        Value::Null,
    );
    assert!(result["problems"].to_string().contains("No native checks"));
    assert!(result["shell"].is_string());
    assert!(result["baseline"].as_str().unwrap().contains("baseline"));
}

#[test]
fn task_start_adopted_commands_remain_required_before_committing_adoption() {
    let f = Project::new();
    f.put("package.json",r#"{"scripts":{"lint":"node --version","check":"node --version","start":"node server.mjs"}}"#);
    let base = f.commit();
    f.configure(
        "npm",
        json!([["npm", "run", "check"], ["npm", "run", "lint"]]),
    );
    let initial = observe(
        f.root(),
        r#"
        import { readAdoption } from './.agents/scripts/adopted.mjs';
        import { applicationRequired } from './.agents/scripts/application-proof.mjs';
        const cwd=process.env.BROCCOLI_FIXTURE_ROOT;
        console.log(JSON.stringify({adoption:readAdoption(cwd),application:applicationRequired({
            cwd,state:{change:'existing'},plan:{project:'adopted',files:['package.json']}
        })}));
    "#,
        Value::Null,
    );
    assert_eq!(initial["application"], true);
    f.configure("npm", json!([["npm", "run", "lint"]]));
    f.commit();
    let result = f.verify(&base, initial["adoption"].clone());
    assert!(
        result["result"]["detail"]
            .as_str()
            .unwrap_or("")
            .contains("removed or changed baseline adopted checks"),
        "{result}"
    );
    assert!(
        fs::metadata(f.root().join(".broccoli/adoption.json"))
            .unwrap()
            .is_file()
    );
}
