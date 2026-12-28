use crate::support::{put, repo};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn fixture() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    for tool in ["pnpm", "cargo"] {
        put(
            temp.path(),
            tool,
            r#"#!/usr/bin/env node
const args = process.argv.slice(2);
if (args.includes(".agents/cli/Cargo.toml") && !process.env.EMPTY_NATIVE)
    console.log("test rust_test_runtime::fixture ... ok");
if (args.includes("workspace:test") && process.env.HARNESS_READY) {
    const deadline=Date.now()+5000;
    while (!require("node:fs").existsSync(process.env.HARNESS_READY)) {
        if (Date.now()>deadline) throw new Error("Harness blocked by Workspace");
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,20);
    }
}
"#,
        );
        fs::set_permissions(temp.path().join(tool), fs::Permissions::from_mode(0o755)).unwrap();
    }
    temp
}
fn run(root: &Path, flags: &[&str], environment: &[(&str, &str)], code: i32) -> String {
    let out = Command::new("node")
        .current_dir(root)
        .args(flags)
        .arg(repo().join(".agents/scripts/check-runner.mjs"))
        .args(["harness", "check"])
        .env_remove("NODE_TEST_CONTEXT")
        .env(
            "PATH",
            format!("{}:{}", root.display(), std::env::var("PATH").unwrap()),
        )
        .env("LAUNCHES", root.join("launches.jsonl"))
        .env("BROCCOLI_CHECK_TIMINGS_FILE", root.join("timings.jsonl"))
        .envs(environment.iter().copied())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}\n{err}",
        String::from_utf8_lossy(&out.stdout)
    );
    err.into_owned()
}
fn records(root: &Path, file: &str) -> Vec<Value> {
    fs::read_to_string(root.join(file))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn invalid_scenario_ids_cannot_disable_rollback_native_test_requirement() {
    let temp = fixture();
    put(
        temp.path(),
        "tests/fixture.test.mjs",
        "console.log('ok');\n",
    );
    for id in ["bad id".to_owned(), vec!["fixture-task"; 33].join(",")] {
        assert!(
            run(
                temp.path(),
                &["--no-warnings"],
                &[("EMPTY_NATIVE", "1"), ("BROCCOLI_SCENARIO_ID", &id)],
                1
            )
            .contains("Native test command did not report a passing test")
        );
    }
}

#[test]
fn prioritize_failed_ci_lanes_without_serializing_independent_lanes() {
    let temp = fixture();
    put(
        temp.path(),
        "tests/fixture.test.mjs",
        r#"
import { writeFileSync } from "node:fs";
writeFileSync(process.env.HARNESS_READY, "");
"#,
    );
    put(
        temp.path(),
        "launch-trace.cjs",
        r#"
const childProcess=require("node:child_process");
const {appendFileSync}=require("node:fs");
const {syncBuiltinESMExports}=require("node:module");
const spawn=childProcess.spawn;
childProcess.spawn=(command,args,options)=>{
    appendFileSync(process.env.LAUNCHES,JSON.stringify(args[0])+"\n");
    return spawn(command,args,options);
};
syncBuiltinESMExports();
"#,
    );
    let preload = temp.path().join("launch-trace.cjs");
    let ready = temp.path().join("harness-ready");
    run(
        temp.path(),
        &["--require", preload.to_str().unwrap()],
        &[
            ("BROCCOLI_FAILED_CHECKS", "Workspace tests"),
            ("HARNESS_READY", ready.to_str().unwrap()),
        ],
        0,
    );
    assert_eq!(
        records(temp.path(), "launches.jsonl")[..2],
        ["artifacts:validate", "workspace:test"].map(Value::from)
    );
    let mut names: Vec<_> = records(temp.path(), "timings.jsonl")
        .into_iter()
        .map(|v| v["name"].clone())
        .collect();
    names.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    assert_eq!(
        names,
        json!([
            "Artifacts",
            "Harness tests",
            "Rust tests",
            "Workspace build",
            "Workspace tests"
        ])
        .as_array()
        .unwrap()
        .as_slice()
    );
}
