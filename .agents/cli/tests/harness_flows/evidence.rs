use crate::common::{checked, git, project, put, read, run, state};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

#[path = "evidence/acceptance.rs"]
mod acceptance;
#[path = "evidence/artifacts.rs"]
mod artifacts;
#[path = "evidence/recovery.rs"]
mod recovery;
#[path = "evidence/scenarios.rs"]
mod scenarios;
#[path = "evidence/verification.rs"]
mod verification;

const REQUIRED_FULL: &[&str] = &[
    "Artifacts",
    "Markdown",
    "Product profile",
    "Workflow rules",
    "Rust format",
    "Rust Clippy",
    "Rust tests",
    "Web checks",
    "Dashboard build",
    "Web build",
    "API build",
    "Playwright",
];

fn matches(output: &str, pattern: &str) {
    assert!(
        Regex::new(pattern).unwrap().is_match(output),
        "expected {pattern} in {output}"
    );
}

fn env_path(bin: &Path) -> OsString {
    env::join_paths(
        std::iter::once(bin.to_path_buf()).chain(env::split_paths(&env::var_os("PATH").unwrap())),
    )
    .unwrap()
}

fn script(dir: &Path, tool: &str, body: &str) {
    put(dir, tool, &format!("#!/bin/sh\n{body}\n"));
    fs::set_permissions(dir.join(tool), fs::Permissions::from_mode(0o755)).unwrap();
}

fn baseline(cwd: &Path) {
    git(cwd, &["init", "-b", "main"]);
    git(cwd, &["add", "."]);
    git(cwd, &["commit", "-m", "Generated baseline"]);
}

fn timing_rows(include_web: bool) -> String {
    REQUIRED_FULL
        .iter()
        .filter(|name| include_web || **name != "Web checks")
        .map(|name| json!({"name": name, "durationMs": 1, "status": "passed"}).to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

struct ScenarioProject {
    _temp: TempDir,
    root: PathBuf,
    tree: PathBuf,
    path: OsString,
}

const SCENARIO_PROPOSAL: &str = "\
## Goal
Handle both cases.

## Why
Users require both operations.

## Approach
Verify each request independently.

### Scenario: Case A
When A is requested, handle A.

### Scenario: Case B
When B is requested, handle B.
";
const PROPOSAL_FILE: &str = "changes/demo/proposal.md";

impl ScenarioProject {
    fn new(compact: bool) -> Self {
        let (temp, root) = project();
        let project_manifest = root.join("package.json");
        let mut pkg: Value =
            serde_json::from_str(&fs::read_to_string(&project_manifest).unwrap()).unwrap();
        // This is a synthetic evidence reporter without an application process.
        pkg["scripts"].as_object_mut().unwrap().remove("dev");
        pkg["scripts"].as_object_mut().unwrap().remove("api");
        fs::write(project_manifest, pkg.to_string()).unwrap();

        let bin = temp.path().join("bin");
        script(
            &bin,
            "cargo",
            r#"case "$1" in --version) echo "1.98.0";; build) exit 0;; *) exit 2;; esac"#,
        );
        script(&bin, "rustc", r#"[ "$1" = --version ] && echo "1.98.0""#);
        script(
            &bin,
            "pnpm",
            r#"case "$1" in
  --version) echo "11.25.0";;
  install) [ "$2" = --frozen-lockfile ];;
  check:ci) exec node .agents/scripts/check-runner.mjs;;
  artifacts:validate|plan) exit 0;;
  roadmap|workflow) [ "$2" = check ];;
  --filter)
    [ "$2" = web ] || exit 2
    case "$3" in
      check) exec node focused-web.mjs "$@";;
      build) exit 0;;
      *) exit 2;;
    esac;;
  exec) [ "$2" = playwright ] && [ "$3" = test ];;
  *) exit 2;;
esac"#,
        );
        put(
            &root,
            "focused-web.mjs",
            r#"import {readFileSync} from "node:fs";
import {pathToFileURL} from "node:url";
const reporterPath = process.argv.find(arg => arg.startsWith("--reporter=/"));
if (reporterPath) {
    const {default: Reporter} = await import(pathToFileURL(reporterPath.slice("--reporter=".length)));
    const reporter = new Reporter();
    for (const name of JSON.parse(readFileSync("apps/web/src/scenario-fixture.test.ts")))
        reporter.onTestCaseResult({name, options: {}, result: () => ({state: "passed"})});
}
"#,
        );
        put(&root, "checks.jsonl", &(timing_rows(false) + "\n"));
        put(
            &root,
            ".agents/scripts/check-runner.mjs",
            r#"import {appendFileSync, readFileSync} from "node:fs";
if (!import.meta.main) throw new Error("Custom check runner is CLI-only");
const output = process.env.BROCCOLI_CHECK_TIMINGS_FILE;
appendFileSync(output, readFileSync("checks.jsonl"));
const passedTests = JSON.parse(readFileSync("apps/web/src/scenario-fixture.test.ts"));
appendFileSync(output, JSON.stringify({name:"Web checks",durationMs:1,status:"passed",passedTests}) + "\n");
"#,
        );
        baseline(&root);
        let tree = root.join(".work/trees/demo");
        let fixture = Self {
            _temp: temp,
            root,
            tree,
            path: env_path(&bin),
        };
        if !compact {
            fixture.run(&[
                "start",
                "feature",
                "Handle both cases",
                "--scope",
                "web",
                "--mode",
                "solo",
            ]);
        }
        let home = if compact {
            &fixture.root
        } else {
            &fixture.tree
        };
        put(home, PROPOSAL_FILE, SCENARIO_PROPOSAL);
        put(
            home,
            "changes/demo/design.md",
            "# Case handling\n\n[Proposal](proposal.md)\n\nDispatch A and B independently.\n",
        );
        if compact {
            git(&fixture.root, &["add", "changes"]);
            git(&fixture.root, &["commit", "-m", "Agreed scenarios"]);
            matches(
                &fixture.run(&[
                    "start",
                    "feature",
                    "Handle both cases",
                    "--scope",
                    "web",
                    "--mode",
                    "solo",
                    "--size",
                    "small",
                ]),
                "active implement",
            );
        } else {
            for note in ["discovery", "requirements", "design", "implement"] {
                fixture.run(&["pass", note]);
            }
        }
        fixture
    }

    fn invoke(&self, args: &[&str], status: i32) -> String {
        workflow(&self.root, args, status, &self.path)
    }

    fn run(&self, args: &[&str]) -> String {
        self.invoke(args, 0)
    }

    fn reject(&self, args: &[&str], pattern: &str) {
        matches(&self.invoke(args, 1), pattern);
    }

    fn put_cases(&self, cases: &[&str]) {
        put(
            &self.tree,
            "apps/web/src/scenario-fixture.test.ts",
            &json!(cases).to_string(),
        );
        put(
            &self.tree,
            "apps/web/src/scenario-fixture.ts",
            "export const implemented = true;\n",
        );
    }

    fn report(&self) -> String {
        read(&self.root, ".work/reports/demo/report.md")
    }

    fn qa(&self) -> Value {
        serde_json::from_str(&self.run(&["handoff", "--qa"])).unwrap()
    }
}

fn workflow(root: &Path, args: &[&str], status: i32, path: &OsString) -> String {
    let (action, rest) = args.split_first().unwrap();
    let mut command = Command::new(crate::common::binary());
    command
        .current_dir(root)
        .env("PATH", path)
        .env_remove("BROCCOLI_SCENARIO_ID")
        .args(["workflow", action, "demo"])
        .args(rest);
    checked(&mut command, status)
}

const BOTH: &[&str] = &["[demo] Case A", "[demo] Case B"];
