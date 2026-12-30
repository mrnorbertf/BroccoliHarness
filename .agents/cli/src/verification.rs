use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{ErrorKind, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Instant;

type Environment = BTreeMap<OsString, OsString>;

const GIT_LOCAL: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_QUARANTINE_PATH",
];

macro_rules! regex {
    ($pattern:literal) => {{
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        #[allow(clippy::regex_creation_in_loops)]
        let re =
            RE.get_or_init(|| regex::Regex::new($pattern).expect("valid verification expression"));
        re
    }};
}

mod adopted;
mod application;
mod batch;
mod cargo_cache;
mod evidence;
pub(crate) use batch::Batch;

fn check_command(root: &Path, program: impl AsRef<OsStr>, env: &Environment) -> Command {
    let mut cmd = Command::new(program);
    cmd.current_dir(root).env_clear().envs(env);
    cmd
}

fn git_command(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(root)
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args);
    for key in GIT_LOCAL {
        cmd.env_remove(key);
    }
    cmd
}

fn git(root: &Path, args: &[&str]) -> Result<Output> {
    let output = git_command(root, args).output()?;
    ensure!(
        output.stdout.len() <= 64 * 1024 * 1024,
        "Candidate Git output exceeded 64 MiB"
    );
    Ok(output)
}

fn required_git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = git(root, args)?;
    ensure!(
        output.status.success(),
        "Git could not {} the candidate",
        args[0]
    );
    Ok(output.stdout)
}

fn git_text(root: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(required_git(root, args)?)?)
}

fn regular(path: &Path) -> Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn manifest(cwd: &Path) -> Result<Value> {
    let file = cwd.join("package.json");
    if regular(&file)?.is_none() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

fn standard_project(pkg: &Value) -> Option<&'static str> {
    let project = if pkg["name"] == "broccoli-harness" {
        "harness"
    } else {
        "product"
    };
    let scripts = &pkg["scripts"];
    let pnpm = !pkg["packageManager"]
        .as_str()
        .is_some_and(|manager| manager.starts_with("npm@"));
    let prefix = if pnpm || project == "harness" {
        "pnpm check:project && "
    } else {
        ""
    };
    let legacy = scripts["check:ci"] == "node .agents/scripts/preflight.mjs --run check:ci:project"
        && scripts["check:project"]
            == format!("node .agents/scripts/check-runner.mjs {project} check")
        && scripts["check:ci:project"]
            == format!("{prefix}node .agents/scripts/check-runner.mjs {project} ci");
    let native = scripts["check:ci"] == "sh .agents/cli/run.sh preflight --run check:ci:project"
        && scripts["check:project"]
            == format!("sh .agents/cli/run.sh check-runner {project} check")
        && scripts["check:ci:project"]
            == format!("{prefix}sh .agents/cli/run.sh check-runner {project} ci");
    (legacy || native).then_some(project)
}

fn committed_base(root: &Path, base: &str) -> bool {
    regex!(r"^[a-f0-9]{40}(?:[a-f0-9]{24})?$").is_match(base)
        && git(root, &["merge-base", "--is-ancestor", base, "HEAD"])
            .is_ok_and(|result| result.status.success())
}

fn git_root(cwd: &Path) -> Result<bool> {
    let root = git(cwd, &["rev-parse", "--show-toplevel"])?;
    if !root.status.success() {
        return Ok(false);
    }
    let path = String::from_utf8(root.stdout)?;
    Ok(Path::new(path.trim_end()).canonicalize()? == cwd.canonicalize()?)
}

fn files_at(root: &Path, state: &Value) -> Result<Option<Vec<String>>> {
    let Some(base) = state["verificationBase"].as_str() else {
        return Ok(None);
    };
    if !committed_base(root, base) || !git_root(root)? {
        return Ok(None);
    }
    if !state["worktree"].is_null() {
        let Some(branch) = state["worktree"]["base"]
            .as_str()
            .filter(|branch| branch.starts_with("refs/heads/"))
        else {
            return Ok(None);
        };
        let upstream = git(root, &["merge-base", "--all", branch, "HEAD"])?;
        if !upstream.status.success() || String::from_utf8(upstream.stdout)?.trim_end() != base {
            return Ok(None);
        }
    }
    let (files, _) = crate::revision::baseline(root, base)?;
    Ok(files
        .as_object()
        .map(|files| files.keys().cloned().collect()))
}

const CHECKS_PROFILE: &str = ".broccoli/checks.json";

#[derive(Debug)]
struct Contract {
    project: &'static str,
    package: Value,
    checks: Option<Value>,
}

fn current_checks(cwd: &Path) -> Result<Option<Value>> {
    let file = cwd.join(CHECKS_PROFILE);
    let Some(meta) = regular(&file)? else {
        return Ok(None);
    };
    #[cfg(unix)]
    let links = {
        use std::os::unix::fs::MetadataExt;
        meta.nlink()
    };
    #[cfg(not(unix))]
    let links = 0;
    ensure!(
        meta.is_file() && links == 1 && meta.len() <= 262_144,
        "Expected a regular .broccoli/checks.json file up to 256 KiB"
    );
    let bytes = fs::read(file)?;
    ensure!(
        bytes.len() <= 262_144,
        "Expected a regular .broccoli/checks.json file up to 256 KiB"
    );
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn boundary_checks(cwd: &Path, base: Option<&str>) -> Result<Option<Value>> {
    let Some(base) = base else { return Ok(None) };
    let entry = git(cwd, &["ls-tree", base, "--", CHECKS_PROFILE])?;
    if !entry.status.success() || entry.stdout.is_empty() {
        return Ok(None);
    }
    ensure!(
        entry.stdout.starts_with(b"100644 blob ") || entry.stdout.starts_with(b"100755 blob "),
        "Invalid baseline {CHECKS_PROFILE}"
    );
    let bytes = required_git(cwd, &["show", &format!("{base}:{CHECKS_PROFILE}")])?;
    Ok(Some(serde_json::from_slice(&bytes)?))
}

#[derive(Debug)]
struct Plan {
    level: &'static str,
    reason: String,
    groups: Vec<String>,
    files: Vec<String>,
    scenarios: Option<Vec<String>>,
    missing_implementation: bool,
    project: &'static str,
    live: bool,
    isolated: bool,
    standard: bool,
    contracts: Vec<Contract>,
    manager: &'static str,
    adoption: Option<Value>,
}

impl Plan {
    fn selections(&self) -> Vec<String> {
        if self.level == "full" {
            vec!["full".to_owned()]
        } else {
            self.groups.clone()
        }
    }
}

fn plan_criteria(state: &Value, root: &Path) -> Result<Vec<Value>> {
    let id = state["change"].as_str().context("Missing task ID")?;
    let names = state["scenarios"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut criteria = Vec::new();
    if names.is_empty() {
        criteria.push(json!({
            "criterion":state["goal"].as_str().filter(|s| !s.is_empty()).unwrap_or(id),
            "check":"Project checks","fixture":"Isolated task checkout","evidence":"Passing verification result"
        }));
    } else {
        let notes = crate::artifacts::scenario_notes(root, id)?;
        for title in names {
            let title = title.as_str().context("Invalid scenario title")?;
            let note = &notes[title];
            criteria.push(json!({
                "criterion":title,"check":format!("[{id}] {title}"),
                "fixture":note["fixture"].as_str().unwrap_or("Isolated task checkout"),
                "evidence":note["evidence"].as_str().unwrap_or("Passing scenario result")
            }));
        }
    }
    Ok(criteria)
}

pub(crate) fn refresh_plan_criteria(state: &mut Value, root: &Path) -> Result<()> {
    state["verificationPlan"]["criteria"] = json!(plan_criteria(state, root)?);
    Ok(())
}

// A forecast describes the intended checks. It never grants evidence or selects a runner.
pub(crate) fn prepare_plan(state: &mut Value, root: &Path) -> Result<()> {
    let criteria = plan_criteria(state, root)?;
    let files = state["adaptive"]["inputs"]["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let project = if manifest(root).unwrap_or_default()["name"] == "broccoli-harness" {
        "harness"
    } else {
        "product"
    };
    let forecast = focused_plan(project, state, files, false);
    state["verificationPlan"] =
        json!({"criteria":criteria,"groups":forecast.selections(),"reason":forecast.reason});
    Ok(())
}

fn record_selection(state: &Value, actor: &mut Value, plan: &Plan) {
    let Some(groups) = state["verificationPlan"]["groups"].as_array() else {
        return;
    };
    let selected = plan.selections();
    let added = selected
        .iter()
        .filter(|name| !groups.iter().any(|old| old == name.as_str()))
        .collect::<Vec<_>>();
    let removed = groups
        .iter()
        .filter(|name| !selected.iter().any(|new| *name == new.as_str()))
        .collect::<Vec<_>>();
    let mut reason = plan.reason.clone();
    if plan.level == "focused"
        && plan.live
        && selected.iter().any(|group| group == "browser")
        && !reason.contains("browser")
    {
        reason.push_str(" · Browser required for application proof");
    }
    actor["checkChanges"] =
        json!({"selected":selected,"added":added,"removed":removed,"reason":reason});
}

fn focused_plan(project: &'static str, state: &Value, files: Vec<String>, merged: bool) -> Plan {
    let full = |reason: &str, files: Vec<String>| Plan {
        level: "full",
        reason: reason.to_owned(),
        groups: Vec::new(),
        files,
        scenarios: None,
        missing_implementation: false,
        project,
        live: false,
        isolated: true,
        standard: true,
        contracts: vec![Contract {
            project,
            package: Value::Null,
            checks: None,
        }],
        manager: "pnpm",
        adoption: None,
    };
    let id = state["change"].as_str().unwrap_or_default();
    if state["legacyRecheck"] == true {
        return full(
            "Fresh verification of an existing historical outcome",
            files,
        );
    }
    if !state["workflow"].is_null() {
        return full("Workflow extension requires full verification", files);
    }
    if !state["recovery"].is_null() {
        return full("Recovery requires isolated full CI", files);
    }
    if id == "release"
        || id.starts_with("release-")
        || state["roles"]
            .as_array()
            .is_some_and(|roles| roles.iter().any(|role| role == "release"))
    {
        return full("Explicit full or release verification", files);
    }
    if state.get("adaptive").is_some() && state.get("inheritedPaths") == Some(&Value::Null) {
        return full("Unavailable initial workspace comparison", files);
    }
    if merged {
        return full("Merged history requires composed verification", files);
    }
    if has_scope(state, &["api", "ai", "mcp"]) {
        return full("Contract or product agent scope", files);
    }
    if files.is_empty() {
        return full("No reliable task diff", files);
    }
    let mut docs = false;
    let mut workspace = false;
    let mut web = false;
    let mut rust = false;
    for file in &files {
        if regex!(r"^(README|CHANGELOG|ROADMAP|docs/.+|changes/[a-z][a-z0-9-]*/(?:proposal|design|ux))\.md$").is_match(file) {
            docs = true;
        } else if regex!(r"(?i)auth|login|session|token|permission|access[-_]?control|rbac|security|secret|billing|payment|migrat|schema|contract|openapi|credential|password|crypto|policy|(?:^|/)api[./]").is_match(file) {
            return full("Sensitive or shared contract change", files);
        } else if project == "harness" && regex!(r"^workspace/(src/|tests/|[^/]+\.mjs$)").is_match(file)
            && regex!(r"\.(?:mjs|jsx|css|html)$").is_match(file)
        {
            workspace = true;
        } else if project == "product" && regex!(r"^apps/web/src/.+\.(?:css|tsx?)$").is_match(file) {
            web = true;
        } else if project == "product" && regex!(r"^apps/backend/src/domain/.+\.rs$").is_match(file) {
            rust = true;
        } else {
            return full("Unmapped or cross-project change", files);
        }
    }
    let groups = [
        (docs, "docs"),
        (web, "web"),
        (rust, "rust"),
        (workspace, "workspace"),
        (web, "browser"),
    ]
    .into_iter()
    .filter(|(required, _)| *required)
    .map(|(_, group)| group.to_owned())
    .collect::<Vec<_>>();
    Plan {
        level: "focused",
        reason: format!("Changed areas — {}", groups.join(", ")),
        groups,
        files,
        scenarios: None,
        missing_implementation: false,
        project,
        live: false,
        isolated: true,
        standard: true,
        contracts: vec![Contract {
            project,
            package: Value::Null,
            checks: None,
        }],
        manager: "pnpm",
        adoption: None,
    }
}

const IMPLEMENTATION_SCOPES: &[&str] = &[
    "backend", "api", "async", "web", "vite", "ui", "e2e", "ai", "mcp",
];

fn has_scope(state: &Value, scopes: &[&str]) -> bool {
    state["scope"].as_array().is_some_and(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .any(|item| scopes.contains(&item))
    })
}

fn effective_implementation(cwd: &Path, base: &str) -> Result<Vec<String>> {
    let mut paths = git_text(
        cwd,
        &["diff", "--name-only", "--no-renames", "-z", base, "--"],
    )?;
    paths.push_str(&git_text(
        cwd,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?);
    let mut files = paths
        .split_terminator('\0')
        .filter(|file| {
            !file.starts_with("changes/")
                && !regex!(r"(?i)\.(md|mdx|rst|adoc)$").is_match(file)
                && (!file.starts_with("docs/")
                    || regex!(r"(?i)\.(html|css|[cm]?[jt]sx?)$").is_match(file))
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    files.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    files.dedup();
    Ok(files)
}

fn implementation_fingerprint(cwd: &Path, files: &[String]) -> Result<String> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    let mut hash = Sha256::new();
    for file in files {
        let path = cwd.join(file);
        if let Some(meta) = regular(&path)? {
            #[cfg(unix)]
            let mode = meta.mode();
            #[cfg(not(unix))]
            let mode = if meta.is_dir() {
                0o40777
            } else if meta.permissions().readonly() {
                0o100444
            } else {
                0o100666
            };
            hash.update(serde_json::to_vec(&json!([file, mode, meta.len()]))?);
            if meta.is_file() {
                hash.update(fs::read(path)?);
            }
        } else {
            hash.update(serde_json::to_vec(&json!([file, null, null]))?);
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn scope_evidence(cwd: &Path, state: &Value, base: Option<&str>, plan: &mut Plan) -> Result<()> {
    let files = base
        .map(|base| effective_implementation(cwd, base))
        .transpose()?
        .unwrap_or_default();
    let known_diff = base.is_some();
    let declared = has_scope(state, IMPLEMENTATION_SCOPES);
    let inherited = if let Some(start) = state["inheritedPaths"].as_object() {
        let mut unchanged = true;
        for file in &files {
            let current = implementation_fingerprint(cwd, std::slice::from_ref(file))?;
            unchanged &= start.get(file).and_then(Value::as_str) == Some(&current);
        }
        unchanged
    } else if let Some(fingerprint) = state["implementationBaseline"].as_str() {
        implementation_fingerprint(cwd, &files)? == fingerprint
    } else {
        false
    };
    plan.missing_implementation =
        known_diff && state["legacyRecheck"] != true && declared && (files.is_empty() || inherited);
    if let Some(stored) = state["scenarios"].as_array() {
        let names =
            crate::artifacts::scenarios(cwd, state["change"].as_str().context("Invalid task ID")?)?;
        ensure!(
            stored.is_empty() || json!(stored) == json!(names),
            "Scenario titles changed. Return to requirements or design with workflow back"
        );
        let app = declared
            || (!inherited
                && files
                    .iter()
                    .any(|path| regex!(r"^(apps|e2e|workspace)/").is_match(path)));
        if !names.is_empty() || app {
            plan.scenarios = Some(names);
        }
    }
    Ok(())
}

fn select(state: &Value, cwd: &Path) -> Result<Option<Plan>> {
    if GIT_LOCAL.iter().any(|key| env::var_os(key).is_some())
        || state
            .get("scenarios")
            .is_some_and(|names| !names.is_array())
    {
        return Ok(None);
    }
    if !state["change"]
        .as_str()
        .is_some_and(|id| regex!(r"^[a-z][a-z0-9-]{0,62}$").is_match(id))
    {
        return Ok(None);
    }
    let Ok(package) = manifest(cwd) else {
        return Ok(None);
    };
    let head = git(cwd, &["rev-parse", "--verify", "HEAD"])?;
    let isolated = head.status.success() && git_root(cwd)?;
    if !isolated && !state["worktree"].is_null() {
        return Ok(None);
    }
    let comparison = files_at(cwd, state).unwrap_or(None);
    let base = state["verificationBase"]
        .as_str()
        .filter(|base| regex!(r"^[a-f0-9]{40}(?:[a-f0-9]{24})?$").is_match(base));
    let baseline = if let Some(base) = base {
        let result = git(cwd, &["show", &format!("{base}:package.json")])?;
        if result.status.success() {
            serde_json::from_slice(&result.stdout)?
        } else {
            Value::Null
        }
    } else {
        Value::Null
    };
    let adoption = adopted::candidate(cwd, state, base)?;
    let standard = standard_project(&package);
    let baseline_standard = standard_project(&baseline);
    let project = if adoption.is_some() {
        "adopted"
    } else if package["name"] == "broccoli-harness" {
        "harness"
    } else {
        "product"
    };
    if !state["failedExpectations"].is_null()
        && state["failedExpectations"]["digest"].as_str() != Some(&expectation_digest(cwd)?)
    {
        return Ok(None);
    }
    let merged = isolated
        && base.is_some_and(|base| {
            git_text(
                cwd,
                &["rev-list", "--merges", "-1", &format!("{base}..HEAD")],
            )
            .is_ok_and(|result| !result.is_empty())
        });
    let known_diff = comparison.is_some();
    let mut plan = focused_plan(project, state, comparison.unwrap_or_default(), merged);
    plan.contracts.clear();
    if let Some(project) = baseline_standard {
        plan.contracts.push(Contract {
            project,
            package: baseline.clone(),
            checks: boundary_checks(cwd, base)?,
        });
    }
    if let Some(project) = standard {
        plan.contracts.push(Contract {
            project,
            package: package.clone(),
            checks: current_checks(cwd)?,
        });
    }
    plan.standard = !plan.contracts.is_empty();
    plan.adoption = adoption;
    plan.isolated = isolated;
    plan.manager = if package["packageManager"]
        .as_str()
        .is_some_and(|manager| manager.starts_with("npm@"))
    {
        "npm"
    } else {
        "pnpm"
    };
    if plan.adoption.is_some() {
        plan.level = "full";
        plan.groups.clear();
        plan.reason = "Existing project native checks".to_owned();
    } else if standard.is_none() {
        if state["legacyRecheck"] != true
            && state["recovery"].is_null()
            && state["workflow"].is_null()
        {
            plan.reason = "Legacy or custom check commands".to_owned();
        }
        plan.level = "full";
        plan.groups.clear();
    }
    plan.live = application::required(cwd, state, &plan, &baseline, &package)?;
    if plan.live
        && plan.level == "focused"
        && project == "product"
        && !plan.groups.iter().any(|group| group == "browser")
    {
        plan.groups.push("browser".to_owned());
    }
    scope_evidence(cwd, state, base.filter(|_| known_diff), &mut plan)?;
    if plan.live && plan.level == "focused" && project == "harness" && !plan.missing_implementation
    {
        return Ok(None);
    }
    Ok(Some(plan))
}

pub fn application_required(state: &Value, cwd: &Path) -> Result<bool> {
    let package = manifest(cwd).unwrap_or(Value::Null);
    let project = if !state["adoptionBaseline"].is_null()
        || regular(&cwd.join(".broccoli/adoption.json"))?.is_some()
    {
        "adopted"
    } else if package["name"] == "broccoli-harness" {
        "harness"
    } else {
        "product"
    };
    let baseline = state["verificationBase"]
        .as_str()
        .filter(|base| regex!(r"^[a-f0-9]{40}(?:[a-f0-9]{24})?$").is_match(base))
        .and_then(|base| git(cwd, &["show", &format!("{base}:package.json")]).ok())
        .filter(|result| result.status.success())
        .map(|result| serde_json::from_slice(&result.stdout))
        .transpose()?
        .unwrap_or(Value::Null);
    let files = files_at(cwd, state).unwrap_or(None).unwrap_or_default();
    let plan = focused_plan(project, state, files, false);
    application::required(cwd, state, &plan, &baseline, &package)
}

pub fn supports(state: &Value, cwd: &Path) -> Result<bool> {
    Ok(select(state, cwd)?.is_some())
}

fn check_environment(
    cwd: &Path,
) -> Result<(Environment, crate::preflight::VerificationEnvironment)> {
    let preflight = crate::preflight::verification_environment(cwd)?;
    let mut env: Environment = env::vars_os().collect();
    if let Some(path) = &preflight.path {
        env.insert("PATH".into(), path.clone());
    }
    Ok((env, preflight))
}

fn docs(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|file| file.ends_with(".md") && !file.starts_with("templates/product/"))
        .cloned()
        .collect()
}

pub fn quick(args: &[String]) -> Result<bool> {
    let usage =
        "Use workflow quick ID or workflow focused ID during implementation or verification";
    ensure!(args.len() == 2, "{usage}");
    let id = &args[1];
    ensure!(
        regex!(r"^[a-z][a-z0-9-]{0,62}$").is_match(id),
        "Expected a task slug"
    );
    let (_, state) = crate::roadmap::load_task(Path::new("."), id)?;
    ensure!(
        state["status"] == "active"
            && matches!(state["stage"].as_str(), Some("implement" | "verify")),
        "{usage}"
    );
    let cwd = crate::revision::task_dir(&state, true)?;
    crate::workflow::pinned(&state, &cwd)?;
    ensure!(
        state["adoptionBaseline"].is_null()
            && regular(&cwd.join(".broccoli/adoption.json"))?.is_none(),
        "Run workflow verify to execute native checks in an isolated candidate."
    );
    let files = files_at(&cwd, &state)?.unwrap_or_default();
    ensure!(
        !files.iter().any(|file| file == ".broccoli/adoption.json"),
        "Run workflow verify to execute native checks in an isolated candidate."
    );
    let package = manifest(&cwd)?;
    let project = if package["name"] == "broccoli-harness" {
        "harness"
    } else {
        "product"
    };
    let (mut env, preflight) = check_environment(&cwd)?;
    ensure!(
        preflight.problems.is_empty(),
        "{}",
        preflight.problems.join(" ")
    );
    env.insert(
        "BROCCOLI_DOC_FILES".into(),
        serde_json::to_string(&docs(&files))?.into(),
    );
    env.insert(
        "BROCCOLI_QUICK_FILES".into(),
        serde_json::to_string(
            &files
                .iter()
                .filter(|file| cwd.join(file).exists())
                .collect::<Vec<_>>(),
        )?
        .into(),
    );
    let mut argv = vec!["check-runner", project, "quick"];
    if project == "product" {
        if files.iter().any(|file| file.starts_with("apps/web/src/")) {
            argv.push("web")
        }
        if files.iter().any(|file| file.ends_with(".rs")) {
            argv.push("rust")
        }
    }
    let result = check_command(&cwd, env::current_exe()?, &env)
        .args(argv)
        .status()?;
    ensure!(result.success(), "Quick checks failed");
    Ok(true)
}

fn local_path(file: &str) -> Result<&Path> {
    let path = Path::new(file);
    ensure!(
        !file.is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(name) if name != ".git")),
        "Git returned a path outside the candidate"
    );
    Ok(path)
}

fn link_stays_local(path: &Path, link: &Path) -> bool {
    let mut depth = path
        .parent()
        .map_or(0, |parent| parent.components().count());
    for part in link.components() {
        match part {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir if depth != 0 => depth -= 1,
            _ => return false,
        }
    }
    true
}

fn regular_parents(root: &Path, path: &Path) -> Result<bool> {
    let mut dir = root.to_owned();
    for part in path.parent().into_iter().flat_map(Path::components) {
        dir.push(part);
        if regular(&dir)?.is_none_or(|meta| !meta.is_dir()) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn copy_candidate(source: &Path, target: &Path) -> Result<Vec<String>> {
    let index = required_git(source, &["ls-files", "--stage", "-z"])?;
    for item in index
        .split(|byte| *byte == 0)
        .filter(|item| !item.is_empty())
    {
        let header = item.split(|byte| *byte == b'\t').next().unwrap_or_default();
        let metadata = std::str::from_utf8(header)?
            .split_whitespace()
            .collect::<Vec<_>>();
        ensure!(
            metadata.first() != Some(&"160000"),
            "Isolated verification does not support Git submodules"
        );
        ensure!(
            metadata.get(2) == Some(&"0"),
            "Resolve Git index conflicts before verification"
        );
    }
    required_git(target, &["read-tree", "--empty"])?;
    let mut index_file = tempfile::tempfile()?;
    index_file.write_all(&index)?;
    index_file.rewind()?;
    let result = git_command(target, &["update-index", "-z", "--index-info"])
        .stdin(Stdio::from(index_file))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    ensure!(result.success(), "Git could not update-index the candidate");
    let names = git_text(
        source,
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    )?;
    let mut inputs = Vec::new();
    let mut links = Vec::new();
    for file in names.split_terminator('\0').collect::<BTreeSet<_>>() {
        let file = local_path(file)?;
        if !regular_parents(source, file)? {
            continue;
        }
        let input = source.join(file);
        let output = target.join(file);
        let Some(meta) = regular(&input)? else {
            continue;
        };
        if meta.is_dir() {
            continue;
        }
        fs::create_dir_all(output.parent().context("Missing candidate path parent")?)?;
        if meta.file_type().is_symlink() {
            let link = fs::read_link(input)?;
            ensure!(
                link_stays_local(file, &link),
                "Candidate contains a symlink outside its worktree"
            );
            #[cfg(unix)]
            std::os::unix::fs::symlink(&link, &output)?;
            #[cfg(not(unix))]
            anyhow::bail!("Candidate symlinks are unsupported on this platform");
            links.push(output);
        } else {
            ensure!(
                meta.is_file(),
                "Candidate contains an unsupported file type"
            );
            inputs.push(file.to_string_lossy().into_owned());
            fs::copy(input, &output)?;
            fs::set_permissions(&output, meta.permissions())?;
        }
    }
    for link in links {
        if link.exists() {
            ensure!(
                link.canonicalize()?.starts_with(target),
                "Candidate contains a symlink outside its worktree"
            );
        }
    }
    let refreshed = git(target, &["update-index", "--refresh"])?;
    ensure!(
        matches!(refreshed.status.code(), Some(0 | 1)),
        "Git could not refresh the candidate index"
    );
    Ok(inputs)
}

#[derive(Clone)]
struct Check {
    kind: &'static str,
    status: Option<i32>,
    isolated: bool,
    detail: String,
}

impl Check {
    fn new(
        kind: &'static str,
        status: Option<i32>,
        isolated: bool,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            status,
            isolated,
            detail: detail.into(),
        }
    }
}

fn step(name: &str, start: Instant, passed: bool) -> Value {
    let duration = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
    json!({"name":name,"durationMs":duration,"status": if passed {"passed"} else {"failed"}})
}

fn timing_rows(file: &Path, full: bool, reuse: &[Value]) -> Result<Vec<Value>> {
    let Some(meta) = regular(file)? else {
        return Ok(Vec::new());
    };
    ensure!(
        meta.is_file() && meta.len() <= 64 * 1024 * 1024,
        "Invalid check report"
    );
    let bytes = fs::read(file)?;
    ensure!(bytes.len() <= 64 * 1024 * 1024, "Invalid check report");
    let body = std::str::from_utf8(&bytes)?.trim();
    let mut rows = Vec::new();
    for line in body.lines() {
        let row: Value = serde_json::from_str(line)?;
        let status = row["status"].as_str().unwrap_or_default();
        if status == "reused" && !full {
            let original = reuse
                .iter()
                .find(|step| step["name"] == row["name"])
                .context("Unexpected reused check")?;
            rows.push(original.clone());
            continue;
        }
        if full {
            ensure!(
                matches!(status, "passed" | "failed"),
                "Invalid full CI result for {}",
                row["name"].as_str().unwrap_or("undefined")
            );
        }
        if let (Some(name), Some(duration), true) = (
            row["name"].as_str(),
            row["durationMs"]
                .as_u64()
                .filter(|value| *value <= 9_007_199_254_740_991),
            matches!(status, "passed" | "failed"),
        ) {
            let mut clean = json!({"name":name,"durationMs":duration,"status":status});
            crate::check_runner::copy_metrics(&row, &mut clean);
            if status == "failed"
                && let Some(diagnostic) = row["diagnostic"].as_str()
            {
                clean["diagnostic"] = json!(diagnostic.chars().take(1000).collect::<String>());
            }
            if status == "passed"
                && row["passedTests"]
                    .as_array()
                    .is_some_and(|tests| tests.iter().all(Value::is_string))
            {
                clean["passedTests"] = row["passedTests"].clone();
            }
            rows.push(clean);
        } else {
            ensure!(!full, "Malformed full CI result");
        }
    }
    Ok(rows)
}

fn check_candidate(
    target: &Path,
    expected: &str,
    plan: &Plan,
    env: &Environment,
    steps: &mut Vec<Value>,
    reuse: &[Value],
) -> Result<Check> {
    let full = plan.level == "full";
    let required = if let Some(profile) = &plan.adoption {
        if !plan.isolated {
            return Ok(Check::new(
                "failed",
                None,
                false,
                "Invalid check inventory: Adopted checks require a Git candidate with a committed base",
            ));
        }
        if plan.standard {
            return Ok(Check::new(
                "failed",
                None,
                true,
                "Invalid check inventory: Adoption cannot replace required standard CI",
            ));
        }
        match adopted::required(profile) {
            Ok(required) => required,
            Err(error) => {
                return Ok(Check::new(
                    "failed",
                    None,
                    true,
                    format!("Invalid check inventory: {error:#}"),
                ));
            }
        }
    } else if full && plan.standard {
        let docs = docs(&plan.files);
        let mut required = indexmap::IndexSet::new();
        for contract in &plan.contracts {
            required.extend(crate::check_runner::required_standard(
                contract.project,
                &contract.package,
                contract.checks.as_ref(),
                target,
                &docs,
            )?);
        }
        required.into_iter().collect()
    } else {
        Vec::new()
    };
    let dir = tempfile::Builder::new()
        .prefix("broccoli-timings-")
        .tempdir()?;
    let file = dir.path().join("steps.jsonl");
    let mut cmd = if plan.adoption.is_some() {
        let mut cmd = check_command(target, std::env::current_exe()?, env);
        cmd.args(["check-runner", "adopted", "ci"]);
        cmd
    } else if full {
        let mut cmd = check_command(target, plan.manager, env);
        if plan.manager == "npm" {
            cmd.arg("run");
        }
        cmd.arg("check:ci");
        cmd
    } else {
        let mut cmd = check_command(target, std::env::current_exe()?, env);
        if reuse.is_empty() {
            cmd.args(["check-runner", plan.project, "focused"])
                .args(&plan.groups);
        } else {
            let mut request = tempfile::tempfile()?;
            let names = reuse
                .iter()
                .filter_map(|step| step["name"].as_str())
                .collect::<Vec<_>>();
            serde_json::to_writer(
                &mut request,
                &json!({"project":plan.project,"groups":plan.groups,"reuse":names}),
            )?;
            request.rewind()?;
            cmd.arg("verification-candidate")
                .stdin(Stdio::from(request));
        }
        cmd
    };
    let start = Instant::now();
    let status = cmd
        .env("BROCCOLI_CHECK_TIMINGS_FILE", &file)
        .env("BROCCOLI_EVIDENCE_VERSION", "2")
        .status()?;
    let mut run = match timing_rows(&file, full, reuse) {
        Ok(rows) => rows,
        Err(error) => {
            return Ok(Check::new(
                "failed",
                status.code(),
                plan.isolated,
                error.to_string(),
            ));
        }
    };
    if run.is_empty() {
        run.push(step(
            if full { "Full CI" } else { "Focused checks" },
            start,
            status.success() && required.is_empty(),
        ));
    }
    let missing = required
        .into_iter()
        .filter(|name| {
            !run.iter()
                .any(|row| row["name"] == name.as_str() && row["status"] == "passed")
        })
        .collect::<Vec<_>>();
    let failed = run.iter().any(|item| item["status"] == "failed");
    steps.extend(run);
    if crate::revision::revision(target)? != expected {
        return Ok(Check::new("changed", status.code(), plan.isolated, ""));
    }
    if !status.success() {
        return Ok(Check::new("failed", status.code(), plan.isolated, ""));
    }
    if full && !missing.is_empty() {
        return Ok(Check::new(
            "failed",
            Some(0),
            plan.isolated,
            format!("Missing passing CI results for {}", missing.join(", ")),
        ));
    }
    if failed {
        return Ok(Check::new(
            "failed",
            Some(0),
            plan.isolated,
            "CI reported failed checks",
        ));
    }
    Ok(Check::new("passed", Some(0), plan.isolated, ""))
}

fn free_bytes(root: &Path) -> Option<u64> {
    let out = Command::new("df")
        .arg("-Pk")
        .arg(root)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = std::str::from_utf8(&out.stdout).ok()?;
    text.lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

fn local_cargo_directory(target: &Path, path: &Path) -> bool {
    let mut current = target.to_owned();
    for part in path.components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) if name != ".git" => current.push(name),
            _ => return false,
        }
        match regular(&current) {
            Ok(Some(metadata)) if metadata.is_dir() => {}
            Ok(None) => {}
            _ => return false,
        }
    }
    current != target
}

fn isolate_cargo_outputs(target: &Path, env: &mut Environment) -> Result<()> {
    let output = target
        .parent()
        .context("Missing isolated root")?
        .join("cargo-output");
    let mut explicit = false;
    let mut isolated = false;
    for key in ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"] {
        let Some(path) = env.get(OsStr::new(key)).filter(|path| !path.is_empty()) else {
            continue;
        };
        explicit = true;
        if !local_cargo_directory(target, Path::new(path)) {
            env.insert(key.into(), output.clone().into_os_string());
            isolated = true;
        }
    }
    if !explicit {
        isolated = env
            .get(OsStr::new("BROCCOLI_CARGO_CACHE"))
            .is_some_and(|v| v == "1")
            || !local_cargo_directory(target, Path::new("target"))
            || !git(target, &["check-ignore", "-q", "--", "target/"])
                .is_ok_and(|result| result.status.success());
        let directory = if isolated {
            output
        } else {
            target.join("target")
        };
        env.insert("CARGO_TARGET_DIR".into(), directory.into_os_string());
    }
    if isolated {
        println!("Cargo artifacts: isolated because Rust embeds CARGO_MANIFEST_DIR");
    }
    Ok(())
}

fn candidate_inputs(
    source: &Path,
    target: &Path,
    env: &mut Environment,
    files: &[String],
    free: Option<u64>,
) -> Result<()> {
    let minimum = env
        .get(OsStr::new("BROCCOLI_MIN_FREE_MIB"))
        .map(|value| {
            value
                .to_str()
                .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|text| text.parse::<u32>().ok())
                .context("Invalid BROCCOLI_MIN_FREE_MIB")
        })
        .transpose()?
        .unwrap_or(256);
    if let Some(bytes) = free {
        ensure!(
            bytes >= u64::from(minimum) * 1048576,
            "Insufficient temporary disk space: {} MiB free, need {minimum} MiB. Free space or change TMPDIR.",
            bytes / 1048576
        );
    } else {
        eprintln!("Temporary disk space unavailable");
    }

    let mut embedded = false;
    for name in files {
        let rust = name.ends_with(".rs");
        let test = regex!(r"(^|/)(tests?|__tests__|e2e)/|[.](test|spec)[.]").is_match(name);
        if !(rust || test && regex!(r"[.](?:[cm]?[jt]sx?|py)$").is_match(name)) {
            continue;
        }
        let path = target.join(name);
        if !path.symlink_metadata()?.is_file() {
            continue;
        }
        let bytes = fs::read(path)?;
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        embedded |= rust && regex!(r#"\benv!\s*\(\s*"CARGO_MANIFEST_DIR""#).is_match(text);
        if !test {
            continue;
        }
        let reads = regex!(
            r#"\b(?:readFileSync|readFile|read_to_string|open)\s*\(\s*["'](?:\./)?((?:[\w.-]+/)*(?:fixtures?|projects|testdata)/[\w./-]+)["']"#
        );
        for line in text
            .lines()
            .map(str::trim_start)
            .filter(|s| !s.starts_with('#') && !s.starts_with("//"))
        {
            for matched in reads.captures_iter(line) {
                let Ok(file) = local_path(&matched[1]) else {
                    continue;
                };
                if !target.join(file).try_exists()?
                    && regular_parents(source, file)?
                    && regular(&source.join(file))?.is_some_and(|m| m.is_file())
                {
                    anyhow::bail!(
                        "Local fixture {} used by {name} is missing from isolated verification. Track a safe fixture or generate it in test setup.",
                        file.display()
                    );
                }
            }
        }
    }
    if embedded {
        isolate_cargo_outputs(target, env)?;
    }
    Ok(())
}

fn isolated(
    source: &Path,
    expected: &str,
    plan: &Plan,
    env: &Environment,
    steps: &mut Vec<Value>,
    reuse: &[Value],
    cache: Option<(&Value, &BTreeMap<String, String>)>,
) -> Check {
    if !plan.isolated {
        return check_candidate(source, expected, plan, env, steps, reuse)
            .unwrap_or_else(|error| Check::new("failed", None, false, format!("{error:#}")));
    }
    if plan.adoption.is_some() && plan.standard {
        return Check::new(
            "failed",
            None,
            true,
            "Invalid check inventory: Adoption cannot replace required standard CI",
        );
    }
    let mut run = || -> Result<Check> {
        let root = tempfile::Builder::new()
            .prefix("broccoli-verify-")
            .tempdir()?;
        let target = root.path().canonicalize()?.join("candidate");
        let path = target
            .to_str()
            .context("Invalid temporary candidate path")?;
        let head = git_text(source, &["rev-parse", "--verify", "HEAD"])?;
        required_git(
            source,
            &[
                "worktree",
                "add",
                "--detach",
                "--no-checkout",
                path,
                head.trim(),
            ],
        )?;
        let checked = (|| {
            let inputs = copy_candidate(source, &target)?;
            if crate::revision::revision(&target)? != expected {
                return Ok(Check::new(
                    "changed",
                    None,
                    true,
                    "Candidate changed while preparing the worktree",
                ));
            }
            let mut env = env.clone();
            for key in GIT_LOCAL
                .iter()
                .chain(["INIT_CWD", "npm_config_local_prefix"].iter())
            {
                env.remove(OsStr::new(key));
            }
            if let Some(original) = env.get(OsStr::new("PATH")) {
                let paths = std::env::split_paths(original).filter(|path| {
                    let mut resolved = PathBuf::new();
                    for component in source.join(path).components() {
                        match component {
                            Component::ParentDir => {
                                resolved.pop();
                            }
                            Component::CurDir => {}
                            component => resolved.push(component),
                        }
                    }
                    !resolved.starts_with(source.join("node_modules"))
                });
                let sanitized = std::env::join_paths(paths)?;
                env.insert("PATH".into(), sanitized);
            }
            let preflight_start = Instant::now();
            if let Err(error) =
                candidate_inputs(source, &target, &mut env, &inputs, free_bytes(&target))
            {
                steps.push(step("Candidate preflight", preflight_start, false));
                return Ok(Check::new("preflight", None, true, format!("{error:#}")));
            }
            let evidence_start = Instant::now();
            if let Err(error) = evidence::preflight(&target, &inputs, plan, &env) {
                steps.push(step("Evidence preflight", evidence_start, false));
                return Ok(Check::new("preflight", None, true, format!("{error:#}")));
            }
            let install = if let Some(profile) = &plan.adoption {
                if profile["manager"] == "python" {
                    env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
                }
                adopted::install(&target, profile, &manifest(&target)?)?
            } else if plan.manager == "npm" {
                Some((
                    "npm".to_owned(),
                    vec![
                        "ci".to_owned(),
                        "--no-audit".to_owned(),
                        "--no-fund".to_owned(),
                    ],
                ))
            } else if target.join("pnpm-lock.yaml").exists() {
                Some((
                    "pnpm".to_owned(),
                    vec!["install".to_owned(), "--frozen-lockfile".to_owned()],
                ))
            } else {
                None
            };
            if let Some((tool, args)) = install {
                let start = Instant::now();
                let install = check_command(&target, tool, &env).args(args).status();
                let passed = install.as_ref().is_ok_and(|status| status.success());
                steps.push(step("Frozen install", start, passed));
                if !passed {
                    return Ok(Check::new(
                        "isolation",
                        install.ok().and_then(|status| status.code()),
                        true,
                        "Frozen dependency install failed",
                    ));
                }
            }
            if crate::revision::revision(&target)? != expected {
                return Ok(Check::new(
                    "changed",
                    None,
                    true,
                    "Dependency setup changed the candidate",
                ));
            }
            if let Some((state, versions)) = cache.filter(|_| plan.project == "product") {
                cargo_cache::run(source, &target, &env, state, versions, |check_env| {
                    check_candidate(&target, expected, plan, check_env, steps, reuse)
                })
            } else {
                check_candidate(&target, expected, plan, &env, steps, reuse)
            }
        })();
        if required_git(source, &["worktree", "remove", "--force", path]).is_err() {
            let dir = root.keep();
            return Ok(Check::new(
                "isolation",
                None,
                true,
                format!(
                    "Could not remove temporary worktree at {}",
                    dir.join("candidate").display()
                ),
            ));
        }
        checked
    };
    run().unwrap_or_else(|error| Check::new("isolation", None, true, format!("{error:#}")))
}

fn project_files(cwd: &Path, prefix: &Path, files: &mut Vec<String>) -> Result<()> {
    const SKIP: &[&str] = &[
        ".git",
        ".work",
        "node_modules",
        "dist",
        "target",
        "test-results",
        "playwright-report",
        "coverage",
        "graphify-out",
        ".DS_Store",
    ];
    for entry in fs::read_dir(cwd.join(prefix))? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().context("Invalid project file name")?;
        if SKIP.contains(&name)
            || name == ".env"
            || (name.starts_with(".env.") && name != ".env.example")
        {
            continue;
        }
        let file = prefix.join(name);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            project_files(cwd, &file, files)?;
        } else if kind.is_file() || kind.is_symlink() {
            files.push(
                file.to_str()
                    .context("Invalid project file path")?
                    .to_owned(),
            );
        }
    }
    Ok(())
}

pub(crate) fn expectation_digest(cwd: &Path) -> Result<String> {
    let mut files = Vec::new();
    project_files(cwd, Path::new(""), &mut files)?;
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut hash = Sha256::new();
    for name in files {
        let test = regex!(r"(^|/)(__tests__|tests?|specs?|e2e|__snapshots__)/|\.(test|spec|snap)(\.|$)|(^|/)(playwright|vitest|jest)\.config\.").is_match(&name);
        if !test && !name.ends_with(".rs") {
            continue;
        }
        let path = cwd.join(&name);
        let bytes = if path.symlink_metadata()?.file_type().is_symlink() {
            fs::read_link(path)?.as_os_str().as_encoded_bytes().to_vec()
        } else {
            fs::read(path)?
        };
        if test
            || [b"#[test]".as_slice(), b"#[cfg(test)]", b"::test]"]
                .iter()
                .any(|pattern| bytes.windows(pattern.len()).any(|bytes| bytes == *pattern))
        {
            hash.update(serde_json::to_string(&name)?);
            hash.update(bytes);
        }
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn failure_context(state: &Value, level: &str, failures: &[String]) -> String {
    let baseline = &state["verificationBase"];
    if let Some(previous) = state["history"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find(|event| {
            matches!(event["action"].as_str(), Some("verify" | "integration"))
                && event["revision"] == *baseline
                && event["isolated"] == true
                && event["verification"]["level"] == level
        })
    {
        let overlap = previous["verification"]["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|step| step["status"] == "failed")
            .filter_map(|step| step["name"].as_str())
            .filter(|name| failures.iter().any(|failure| failure == *name))
            .collect::<Vec<_>>();
        if !overlap.is_empty() {
            return format!(
                "Same check failed on the isolated base ({}). Compare failure logs before attributing the cause",
                overlap.join(", ")
            );
        }
    }
    "Base failure unconfirmed. Compare the failing check on a clean task base before changing unrelated files".to_owned()
}

fn run_verification(
    state: &mut Value,
    actor: &mut Value,
    cwd: &Path,
    sha: &str,
    plan: &Plan,
    request: Request<'_>,
) -> Result<Check> {
    let Request {
        preview,
        manual,
        batch,
        ..
    } = request;
    let start = Instant::now();
    let id = state["change"]
        .as_str()
        .context("Invalid task ID")?
        .to_owned();
    ensure!(
        manual.is_empty() || plan.scenarios.is_some(),
        "No scenario needs a manual observation"
    );
    let manual =
        evidence::manual_exceptions(manual, plan.scenarios.as_deref().unwrap_or_default())?;
    if !preview {
        record_selection(state, actor, plan);
    }
    println!("Verification: {} · {}", plan.level, plan.reason);
    if plan.missing_implementation {
        state
            .as_object_mut()
            .context("Invalid checkpoint")?
            .shift_remove("focused");
        let scopes = state["scope"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        let detail = format!(
            "Missing implementation for {}. No new implementation changes since task start. Return to implement and check the task worktree",
            scopes.join(", ")
        );
        let row = step("Scope check", start, false);
        actor["verification"] = json!({"level":plan.level,"reason":detail,"durationMs":row["durationMs"],"steps":[row]});
        return Ok(Check::new("failed", None, false, detail));
    }
    ensure!(
        !preview || plan.level == "focused",
        "Full CI required. Use workflow verify at verification."
    );
    let roadmap = crate::roadmap::verification_digest(state)?;
    actor["roadmapDigest"] = json!(roadmap);
    let (mut env, preflight) = check_environment(cwd)?;
    let mut steps = vec![step("Preflight", start, preflight.problems.is_empty())];
    for key in [
        "npm_lifecycle_script",
        "BROCCOLI_SCENARIO_ID",
        "BROCCOLI_EVIDENCE_DIR",
        "BROCCOLI_CANDIDATE",
    ] {
        env.remove(OsStr::new(key));
    }
    if let Some(batch) = batch {
        env.insert("BROCCOLI_SCENARIO_ID".into(), batch.ids.join(",").into());
        env.insert("BROCCOLI_CANDIDATE".into(), sha.into());
    } else if plan.scenarios.is_some() {
        env.insert("BROCCOLI_SCENARIO_ID".into(), id.clone().into());
    }
    if plan.live {
        env.insert("BROCCOLI_CANDIDATE".into(), sha.into());
    }
    let previous = state
        .as_object_mut()
        .context("Invalid checkpoint")?
        .shift_remove("focused");
    let source = cwd.canonicalize()?;
    let root = std::env::current_dir()?;
    let key = if plan.level == "focused" && preflight.problems.is_empty() {
        Some(evidence::key(
            state,
            &source,
            sha,
            plan,
            &roadmap,
            &preflight.versions,
            &env,
        )?)
    } else {
        None
    };
    env.remove(OsStr::new("BROCCOLI_FAILED_CHECKS"));
    let cached = previous.as_ref().filter(|value| {
        !plan.live
            && key
                .as_ref()
                .is_some_and(|key| evidence::valid(&root, &id, value, key))
    });
    let mut source_duration = None;
    let mut evidence_path = None;
    let mut check = if !preflight.problems.is_empty() {
        Check::new("preflight", None, false, preflight.problems.join(" "))
    } else if let Some(previous) = cached.filter(|record| record["complete"] == true) {
        actor["evidence"] = previous["evidence"].clone();
        source_duration = previous["durationMs"].as_u64();
        let reused = previous["steps"]
            .as_array()
            .context("Invalid focused evidence")?;
        steps.extend(reused.iter().cloned());
        println!("Reused {} successful steps", reused.len());
        Check::new("passed", Some(0), true, "")
    } else {
        env.insert(
            "BROCCOLI_DOC_FILES".into(),
            serde_json::to_string(&docs(&plan.files))?.into(),
        );
        let contract = batch
            .map(|_| Batch::contract(state, &source, sha, plan, &preflight.versions, &env))
            .transpose()?;
        let shared = if let (Some(cache), Some(key)) = (batch, contract.as_ref()) {
            cache.reuse(key, actor, &mut steps, &mut evidence_path)?
        } else {
            None
        };
        if let Some(check) = shared {
            check
        } else {
            match crate::report::start_evidence(&id) {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .context("Invalid evidence folder")?;
                    actor["evidence"] = json!(name);
                    env.insert("BROCCOLI_EVIDENCE_DIR".into(), path.as_os_str().to_owned());
                    evidence_path = Some(path);
                }
                Err(_) => {
                    eprintln!("Could not create screenshot directory. Continuing without captures.")
                }
            }
            let retry = cached
                .and_then(|previous| previous["steps"].as_array())
                .map(Vec::as_slice)
                .unwrap_or_default();
            let latest = (plan.level == "full")
                .then(|| {
                    state["history"].as_array()?.iter().rev().find(|event| {
                        matches!(event["action"].as_str(), Some("verify" | "integration"))
                    })
                })
                .flatten();
            let priority = latest
                .filter(|event| {
                    event["isolated"] == true
                        && event["status"] == "blocked"
                        && event["verification"]["level"] == "full"
                })
                .and_then(|event| event["verification"]["steps"].as_array())
                .map_or(retry, Vec::as_slice);
            let failures = priority
                .iter()
                .filter(|step| step["status"] == "failed")
                .filter_map(|step| step["name"].as_str())
                .collect::<Vec<_>>();
            env.insert("BROCCOLI_FAILED_CHECKS".into(), failures.join(",").into());
            let reuse = retry
                .iter()
                .filter(|step| step["status"] == "reused" && step["name"] != "Frozen install")
                .cloned()
                .collect::<Vec<_>>();
            let result = isolated(
                &source,
                sha,
                plan,
                &env,
                &mut steps,
                &reuse,
                Some((state, &preflight.versions)),
            );
            if let (Some(cache), Some(key), Some(path)) = (batch, contract, evidence_path.as_ref())
                && result.kind == "passed"
                && crate::revision::revision(cwd)? == sha
            {
                cache.store(key, &id, path, &steps[1..], &result)?;
            }
            result
        }
    };
    let failed_checks = steps
        .iter()
        .filter(|step| step["status"] == "failed")
        .filter_map(|step| step["name"].as_str())
        .filter(|name| !matches!(*name, "Scope check" | "Preflight" | "Frozen install"))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if check.kind == "failed" && !state["adaptive"].is_null() {
        let detail = failure_context(state, plan.level, &failed_checks);
        if check.detail.is_empty() {
            check.detail = detail;
        } else {
            check.detail = format!("{}. {detail}", check.detail);
        }
    }
    let keep_focused_failure =
        check.kind == "failed" && steps.iter().any(|step| step["status"] == "failed");
    let stable = (check.kind == "passed" || keep_focused_failure)
        && crate::revision::revision(cwd)? == sha
        && crate::roadmap::verification_digest(state)? == roadmap
        && cached.is_none_or(|record| {
            key.as_ref()
                .is_some_and(|key| evidence::valid(&root, &id, record, key))
        });
    if check.kind == "passed" && !stable {
        check.kind = "changed";
    }
    if let Some(names) = &plan.scenarios
        && check.kind == "passed"
    {
        let scenarios = evidence::scenarios(&id, names, &steps, &manual);
        let missing = scenarios
            .iter()
            .filter(|row| matches!(row["status"].as_str(), Some("missing" | "manual")))
            .map(|row| format!("[{id}] {}", row["name"].as_str().unwrap_or("<test title>")))
            .collect::<Vec<_>>();
        actor["scenarios"] = json!(scenarios);
        if !missing.is_empty() {
            check = Check::new(
                "failed",
                None,
                check.isolated,
                format!("Missing passing tests — {}", missing.join(", ")),
            );
        }
    }
    if plan.live
        && (check.kind == "passed"
            || evidence_path
                .as_ref()
                .is_some_and(|path| path.join(application::PROOF).exists()))
        && let Some(detail) = application::proof(cwd, state, actor, sha, evidence_path.as_deref())
    {
        check.kind = "failed";
        check.detail = if check.detail.is_empty() {
            detail
        } else {
            format!("{}. {detail}", check.detail)
        };
    }
    let duration = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
    let passed = check.kind == "passed";
    if check.kind != "preflight" {
        actor["isolated"] = json!(check.isolated);
    }
    if !preview && !passed && !failed_checks.is_empty() {
        let mut notes = Vec::new();
        if !check.detail.is_empty() {
            notes.push(check.detail.as_str());
        }
        notes.extend(
            steps
                .iter()
                .filter(|step| step["status"] == "failed")
                .filter_map(|step| step["diagnostic"].as_str())
                .filter(|diagnostic| !diagnostic.is_empty()),
        );
        let detail = if notes.is_empty() {
            "Failed check did not provide an assertion message".to_owned()
        } else {
            notes.join(" · ")
        };
        let mut failure = json!({"revision":sha,"digest":expectation_digest(cwd)?,"failures":failed_checks,"detail":detail});
        if let Some(evidence) = actor.get("evidence") {
            failure["evidence"] = evidence.clone();
        }
        if state["failedExpectations"].is_null() {
            state["failedExpectations"] = failure.clone();
        }
        actor["failedExpectations"] = failure;
    } else if !preview && passed {
        state
            .as_object_mut()
            .context("Invalid checkpoint")?
            .shift_remove("failedExpectations");
    }
    let mut verification =
        json!({"level":plan.level,"reason":plan.reason,"durationMs":duration,"steps":steps});
    if let Some(duration) = source_duration {
        verification["sourceDurationMs"] = json!(duration);
    }
    actor["verification"] = verification;
    if let Some(key) = &key
        && check.isolated
        && ((preview && passed) || (keep_focused_failure && stable))
        && let Some(record) = evidence::record(&root, &id, key, actor, passed, cached)?
    {
        state["focused"] = record;
    }
    Ok(check)
}

pub fn supports_focused(state: &Value, cwd: &Path) -> Result<bool> {
    supports(state, cwd)
}

pub fn focused(state: &mut Value, cwd: &Path, sha: &str) -> Result<Option<(bool, Value)>> {
    let Some(plan) = select(state, cwd)? else {
        return Ok(None);
    };
    let mut actor = json!({});
    let check = run_verification(
        state,
        &mut actor,
        cwd,
        sha,
        &plan,
        Request {
            preview: true,
            ..Default::default()
        },
    )?;
    if check.kind != "passed" && !check.detail.is_empty() {
        eprintln!("{}", check.detail);
    }
    Ok(Some((check.kind == "passed", actor)))
}

#[derive(Default)]
pub(crate) struct Request<'a> {
    pub force: bool,
    pub manual: &'a [String],
    pub batch: Option<&'a Batch>,
    pub preview: bool,
}
pub fn verify(
    state: &mut Value,
    actor: &mut Value,
    cwd: &Path,
    sha: &str,
    note: &str,
    request: Request<'_>,
) -> Result<Option<(bool, String, &'static str)>> {
    let force = request.force;
    let Some(mut plan) = select(state, cwd)? else {
        return Ok(None);
    };
    if force && state["legacyRecheck"] != true {
        plan.level = "full";
        plan.reason = "Explicit full or release verification".to_owned();
        plan.groups.clear();
    }
    let check = run_verification(state, actor, cwd, sha, &plan, request)?;
    let passed = check.kind == "passed";
    let label = if plan.level != "full" {
        "Focused checks"
    } else if plan.adoption.is_some() {
        "native checks"
    } else if plan.manager == "npm" {
        "npm run check:ci"
    } else {
        "pnpm check:ci"
    };
    let mut result = if check.kind == "preflight" {
        format!("Preflight failed — {note}")
    } else {
        let status = check
            .status
            .map_or_else(|| check.kind.to_owned(), |status| status.to_string());
        format!("{label} ({status}) — {note}")
    };
    if !check.detail.is_empty() {
        result.push_str(&format!(". {}", check.detail));
    }
    if !passed {
        result.push_str(". Check the revision, fix the issue and retry.");
    }
    Ok(Some((passed, result, check.kind)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Result<tempfile::TempDir> {
        let root = tempfile::tempdir()?;
        required_git(root.path(), &["init", "-q"])?;
        fs::write(root.path().join("README.md"), "# Broccoli\n")?;
        fs::write(
            root.path().join("pnpm-lock.yaml"),
            "lockfileVersion: '9.0'\n",
        )?;
        fs::write(
            root.path().join("package.json"),
            serde_json::to_vec(&json!({
                "name":"broccoli-harness",
                "packageManager":"pnpm@11.25.0",
                "scripts":{
                    "check:ci":"node .agents/scripts/preflight.mjs --run check:ci:project",
                    "check:project":"node .agents/scripts/check-runner.mjs harness check",
                    "check:ci:project":"pnpm check:project && node .agents/scripts/check-runner.mjs harness ci"
                }
            }))?,
        )?;
        required_git(root.path(), &["add", "."])?;
        required_git(
            root.path(),
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "fixture",
            ],
        )?;
        Ok(root)
    }

    #[test]
    fn recognizes_legacy_and_native_harness_contracts() -> Result<()> {
        let root = fixture()?;
        let mut contract = manifest(root.path())?;
        assert_eq!(standard_project(&contract), Some("harness"));
        contract["scripts"]["check:ci"] =
            json!("sh .agents/cli/run.sh preflight --run check:ci:project");
        assert!(standard_project(&contract).is_none());
        contract["scripts"]["check:project"] =
            json!("sh .agents/cli/run.sh check-runner harness check");
        contract["scripts"]["check:ci:project"] =
            json!("pnpm check:project && sh .agents/cli/run.sh check-runner harness ci");
        assert_eq!(standard_project(&contract), Some("harness"));
        contract["scripts"]["check:ci:project"] =
            json!("sh .agents/cli/run.sh check-runner harness ci");
        assert!(standard_project(&contract).is_none());
        Ok(())
    }

    #[test]
    fn focuses_known_groups_and_requires_full_ci_for_shared_inputs() {
        let plan = |project, files: &[&str]| {
            focused_plan(
                project,
                &json!({}),
                files.iter().map(|file| (*file).to_owned()).collect(),
                false,
            )
        };
        for (files, groups) in [
            (&["README.md", "docs/intro.md"][..], &["docs"][..]),
            (&["apps/web/src/style.css"][..], &["web", "browser"][..]),
            (&["apps/backend/src/domain/cart.rs"][..], &["rust"][..]),
            (
                &["apps/web/src/main.tsx", "apps/backend/src/domain/cart.rs"][..],
                &["web", "rust", "browser"][..],
            ),
        ] {
            assert_eq!(plan("product", files).groups, groups);
        }
        for file in [
            "Cargo.lock",
            "openapi.json",
            "apps/backend/src/main.rs",
            "something",
            "apps/backend/src/domain/auth.rs",
            "apps/web/src/permissions.ts",
            "package.json",
            "apps/backend/src/domain/migrations/a.rs",
            ".agents/scripts/workflow.mjs",
        ] {
            assert_eq!(
                plan("product", &["README.md", file]).level,
                "full",
                "{file}"
            );
        }
        assert_eq!(plan("product", &[]).level, "full");
        assert_eq!(
            plan("harness", &["templates/product/README.md"]).level,
            "full"
        );
        assert_eq!(
            plan("harness", &["workspace/service.mjs"]).groups,
            ["workspace"]
        );
    }

    #[test]
    fn verification_plan_reconciles_real_diff_with_file_hints() -> Result<()> {
        let root = fixture()?;
        let cwd = root.path().canonicalize()?;
        let base = git_text(&cwd, &["rev-parse", "HEAD"])?.trim().to_owned();
        let mut state = json!({
            "change":"books",
            "verificationBase":base,
            "adaptive":{"inputs":{"files":["README.md","workspace/src/books.mjs"]}}
        });
        prepare_plan(&mut state, &cwd)?;
        let original = state.clone();
        assert_eq!(
            state["verificationPlan"]["groups"],
            json!(["docs", "workspace"])
        );
        fs::write(cwd.join("README.md"), "# Revised introduction\n")?;
        let plan = select(&state, &cwd)?.context("Missing verification selection")?;
        assert_eq!(plan.files, ["README.md"]);
        assert_eq!(plan.level, "focused");
        assert_eq!(plan.groups, ["docs"]);
        let mut actor = json!({});
        record_selection(&state, &mut actor, &plan);
        assert_eq!(
            actor["checkChanges"],
            json!({
                "selected":["docs"],"added":[],"removed":["workspace"],"reason":"Changed areas — docs"
            })
        );
        assert_eq!(state, original);
        Ok(())
    }

    #[test]
    fn diff_includes_commits_moves_index_worktree_and_new_paths() -> Result<()> {
        let root = fixture()?;
        let cwd = root.path();
        let base = git_text(cwd, &["rev-parse", "HEAD"])?.trim().to_owned();
        let state = json!({"change":"documents","verificationBase":base});
        required_git(cwd, &["mv", "pnpm-lock.yaml", "moved.yaml"])?;
        required_git(
            cwd,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "move",
            ],
        )?;
        fs::write(cwd.join("staged"), "fixture")?;
        required_git(cwd, &["add", "staged"])?;
        fs::write(cwd.join("new file"), "fixture")?;
        fs::remove_file(cwd.join("README.md"))?;
        assert_eq!(
            files_at(cwd, &state)?.context("Missing comparison")?,
            [
                "README.md",
                "moved.yaml",
                "new file",
                "pnpm-lock.yaml",
                "staged"
            ]
        );
        assert!(files_at(cwd, &json!({"verificationBase":"missing"}))?.is_none());
        Ok(())
    }

    #[test]
    fn compares_failures_only_with_isolated_evidence_on_the_exact_base() {
        let base = "a".repeat(40);
        let mut state = json!({"verificationBase":base,"history":[{
            "action":"verify","revision":base,"isolated":true,
            "verification":{"level":"full","steps":[{"name":"Rust format","status":"failed"}]}
        }]});
        let failures = ["Rust format".to_owned()];
        assert!(failure_context(&state, "full", &failures).contains("Same check failed"));
        assert!(failure_context(&state, "focused", &failures).contains("unconfirmed"));
        state["history"][0]["isolated"] = json!(false);
        assert!(failure_context(&state, "full", &failures).contains("unconfirmed"));
        state["history"][0]["isolated"] = json!(true);
        state["history"][0]["revision"] = json!(format!("{base}+dirty.123"));
        assert!(failure_context(&state, "full", &failures).contains("unconfirmed"));
    }

    #[test]
    fn selects_focused_and_full_without_weakening_application_gates() -> Result<()> {
        let root = fixture()?;
        let base = git_text(root.path(), &["rev-parse", "HEAD"])?
            .trim()
            .to_owned();
        fs::write(root.path().join("README.md"), "# Updated\n")?;
        let mut state = json!({"change":"documentation","verificationBase":base,"scenarios":[]});
        let plan = select(&state, root.path())?.context("Expected supported plan")?;
        assert_eq!(plan.level, "focused");
        assert_eq!(plan.groups, ["docs"]);
        fs::write(root.path().join("data.txt"), "unmapped")?;
        assert_eq!(
            select(&state, root.path())?
                .context("Expected supported plan")?
                .level,
            "full"
        );
        state["scope"] = json!(["backend"]);
        let plan = select(&state, root.path())?.context("Expected proof-gated plan")?;
        assert_eq!(plan.scenarios, Some(Vec::new()));
        assert!(!plan.missing_implementation);
        fs::remove_file(root.path().join("data.txt"))?;
        assert!(
            select(&state, root.path())?
                .context("Expected proof-gated plan")?
                .missing_implementation
        );
        fs::create_dir(root.path().join(".broccoli"))?;
        fs::write(root.path().join(".broccoli/application.json"), "{}")?;
        assert!(
            select(&state, root.path())?
                .context("Expected application proof plan")?
                .live
        );
        fs::remove_file(root.path().join(".broccoli/application.json"))?;
        state["scope"] = json!([]);
        state["failedExpectations"] = json!({"digest":"previous-failure"});
        assert!(!supports(&state, root.path())?);
        Ok(())
    }

    #[test]
    fn report_rows_require_fresh_full_results_and_recognized_focused_reuse() -> Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("timings");
        let fresh = json!({"name":"Harness tests","durationMs":2,"cpuMs":4,"status":"passed","elapsedBudgetMs":3,"cpuBudgetMs":6,"passedTests":["kept"]});
        fs::write(&file, fresh.to_string())?;
        assert_eq!(timing_rows(&file, true, &[])?, [fresh]);
        let original = json!({"name":"Artifacts","status":"reused","durationMs":2,"cpuMs":4,"sourceEvidence":"run-fixture"});
        fs::write(&file, b"{\"name\":\"Artifacts\",\"status\":\"reused\"}\n")?;
        assert!(timing_rows(&file, true, std::slice::from_ref(&original)).is_err());
        assert!(timing_rows(&file, false, &[]).is_err());
        assert_eq!(
            timing_rows(&file, false, std::slice::from_ref(&original))?,
            [original]
        );
        fs::write(&file, b"{\"name\":\"Artifacts\",\"status\":\"passed\"}\n")?;
        assert!(timing_rows(&file, true, &[]).is_err());
        Ok(())
    }

    #[test]
    fn evidence_preflight_stops_before_install() -> Result<()> {
        let root = fixture()?;
        let source = root.path().canonicalize()?;
        let mut pkg = manifest(&source)?;
        pkg["name"] = json!("product");
        for script in ["check:project", "check:ci:project"] {
            pkg["scripts"][script] = json!(
                pkg["scripts"][script]
                    .as_str()
                    .unwrap()
                    .replace("harness", "product")
            );
        }
        fs::write(source.join("package.json"), serde_json::to_vec(&pkg)?)?;
        fs::write(
            source.join("view.test.ts"),
            "import {it} from 'vitest'; it('[other] Inspect', () => {})",
        )?;
        let mut plan = focused_plan("product", &json!({}), vec![], false);
        plan.scenarios = Some(vec![]);
        let env = Environment::from([
            ("BROCCOLI_SCENARIO_ID".into(), "audit".into()),
            ("PATH".into(), "/usr/bin:/bin".into()),
        ]);
        let mut steps = Vec::new();
        let sha = crate::revision::revision(&source)?;
        let result = isolated(&source, &sha, &plan, &env, &mut steps, &[], None);
        assert_eq!(result.kind, "preflight", "{}", result.detail);
        assert!(result.detail.contains("[audit]"), "{}", result.detail);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0]["name"], "Evidence preflight");
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn freezes_and_copies_candidate_but_rejects_incomplete_gates_and_revision_drift() -> Result<()>
    {
        use std::os::unix::fs::PermissionsExt;
        let root = fixture()?;
        let mock = tempfile::tempdir()?;
        let pnpm = mock.path().join("pnpm");
        fs::write(
            &pnpm,
            r#"#!/bin/sh
if [ "$1" = install ]; then
  [ "$2" = --frozen-lockfile ] && [ -f pnpm-lock.yaml ]
  exit $?
fi
[ "$1" = check:ci ] || exit 7
[ "$(cat README.md)" = "working changes" ] || exit 8
[ "$(git show :README.md)" = "index changes" ] || exit 9
[ -f new.txt ] || exit 10
[ "$BROCCOLI_EVIDENCE_VERSION" = 2 ] || exit 11
if [ "$VERIFY_FIXTURE" = source-changed ]; then
  printf 'source changed' > "$VERIFY_SOURCE_FILE"
  [ "$(cat new.txt)" = "candidate only" ] || exit 12
fi
if [ "$VERIFY_FIXTURE" = failed ]; then
  exit 7
fi
if [ "$VERIFY_FIXTURE" = drift ]; then
  printf 'mutated' > new.txt
fi
if [ "$VERIFY_FIXTURE" = missing ]; then
  printf '%s\n' '{"name":"Artifacts","status":"passed","durationMs":1}' > "$BROCCOLI_CHECK_TIMINGS_FILE"
  exit 0
fi
for name in "Artifacts" "Markdown" "Harness tests" "Rust tests" "Workspace tests" "Workspace build" "Generated project and browser"; do
  if [ "$VERIFY_FIXTURE" = missing-native ] && [ "$name" = "Rust tests" ]; then
    continue
  fi
  printf '{"name":"%s","status":"passed","durationMs":1}\n' "$name"
done > "$BROCCOLI_CHECK_TIMINGS_FILE"
"#,
        )?;
        fs::set_permissions(&pnpm, fs::Permissions::from_mode(0o700))?;
        let source = root.path().canonicalize()?;
        fs::write(source.join("README.md"), "index changes")?;
        required_git(&source, &["add", "README.md"])?;
        fs::write(source.join("README.md"), "working changes")?;
        fs::write(source.join("new.txt"), "candidate only")?;
        let expected = crate::revision::revision(&source)?;
        let mut env: Environment = env::vars_os().collect();
        let path = std::env::join_paths(
            std::iter::once(mock.path().to_owned()).chain(std::env::split_paths(
                env.get(OsStr::new("PATH"))
                    .cloned()
                    .unwrap_or_default()
                    .as_os_str(),
            )),
        )?;
        env.insert("PATH".into(), path);
        env.insert(
            "VERIFY_SOURCE_FILE".into(),
            source.join("new.txt").into_os_string(),
        );
        let plan = focused_plan(
            "harness",
            &json!({}),
            vec!["README.md".into(), "new.txt".into()],
            false,
        );
        assert_eq!(plan.level, "full");
        for (attempt, want) in [
            ("pass", "passed"),
            ("failed", "failed"),
            ("missing", "failed"),
            ("missing-native", "failed"),
            ("drift", "changed"),
            ("source-changed", "passed"),
        ] {
            env.insert("VERIFY_FIXTURE".into(), attempt.into());
            let mut steps = Vec::new();
            let result = isolated(&source, &expected, &plan, &env, &mut steps, &[], None);
            assert_eq!(result.kind, want, "{}", result.detail);
            if attempt == "missing-native" {
                assert_eq!(result.detail, "Missing passing CI results for Rust tests");
            }
            assert_eq!(steps[0]["name"], "Frozen install");
            if attempt == "source-changed" {
                assert_eq!(
                    fs::read_to_string(source.join("new.txt"))?,
                    "source changed"
                );
                fs::write(source.join("new.txt"), "candidate only")?;
            } else {
                assert_eq!(
                    fs::read_to_string(source.join("new.txt"))?,
                    "candidate only"
                );
            }
            assert_eq!(crate::revision::revision(&source)?, expected);
            assert_eq!(
                git_text(&source, &["worktree", "list", "--porcelain"])?
                    .matches("worktree ")
                    .count(),
                1
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod environment_preflight {
    use super::*;

    #[test]
    fn protect_isolated_checks() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path();
        let target = src.join("candidate");
        fs::create_dir_all(target.join("tests"))?;
        fs::create_dir_all(src.join("fixtures"))?;
        fs::write(src.join("fixtures/book.json"), "private")?;
        fs::write(
            target.join("tests/book.test.ts"),
            "readFileSync('fixtures/book.json')",
        )?;
        let mut files = vec!["tests/book.test.ts".to_owned()];
        let shared = src.join("shared");
        fs::create_dir(&shared)?;
        fs::write(shared.join("marker"), "keep")?;
        let mut env =
            Environment::from([("CARGO_TARGET_DIR".into(), shared.clone().into_os_string())]);
        env.insert("BROCCOLI_MIN_FREE_MIB".into(), "+256".into());
        assert!(
            candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))
                .unwrap_err()
                .to_string()
                .contains("Invalid BROCCOLI_MIN_FREE_MIB")
        );
        env.remove(OsStr::new("BROCCOLI_MIN_FREE_MIB"));
        assert!(
            candidate_inputs(src, &target, &mut env, &files, Some(1))
                .unwrap_err()
                .to_string()
                .contains("space")
        );
        assert!(
            candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))
                .unwrap_err()
                .to_string()
                .contains("fixtures/book.json")
        );
        fs::create_dir(target.join("fixtures"))?;
        fs::write(target.join("fixtures/book.json"), "test")?;
        candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))?;
        assert_eq!(env[OsStr::new("CARGO_TARGET_DIR")], shared);
        files.push("main.rs".to_owned());
        fs::write(
            target.join("main.rs"),
            r#"fn main(){println!("{}",env!("CARGO_MANIFEST_DIR"));}"#,
        )?;
        candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))?;
        assert_eq!(
            env[OsStr::new("CARGO_TARGET_DIR")],
            src.join("cargo-output")
        );
        env.insert("CARGO_TARGET_DIR".into(), "./local/target".into());
        env.insert("CARGO_BUILD_TARGET_DIR".into(), "../shared".into());
        candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))?;
        assert_eq!(env[OsStr::new("CARGO_TARGET_DIR")], "./local/target");
        assert_eq!(
            env[OsStr::new("CARGO_BUILD_TARGET_DIR")],
            src.join("cargo-output")
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("../shared", target.join("linked"))?;
            env.insert("CARGO_TARGET_DIR".into(), "linked/nested".into());
            env.insert("CARGO_BUILD_TARGET_DIR".into(), "local/build".into());
            candidate_inputs(src, &target, &mut env, &files, Some(u64::MAX))?;
            assert_eq!(
                env[OsStr::new("CARGO_TARGET_DIR")],
                src.join("cargo-output")
            );
            assert_eq!(env[OsStr::new("CARGO_BUILD_TARGET_DIR")], "local/build");
        }
        required_git(&target, &["init", "-q"])?;
        // Negate any global rule so the test controls whether target is ignored.
        fs::write(target.join(".gitignore"), "!target/\n")?;
        let mut defaults = Environment::new();
        candidate_inputs(src, &target, &mut defaults, &files, Some(u64::MAX))?;
        assert_eq!(
            defaults[OsStr::new("CARGO_TARGET_DIR")],
            src.join("cargo-output")
        );
        fs::write(target.join(".gitignore"), "target/\n")?;
        defaults.clear();
        candidate_inputs(src, &target, &mut defaults, &files, Some(u64::MAX))?;
        assert_eq!(
            defaults[OsStr::new("CARGO_TARGET_DIR")],
            target.join("target")
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("../shared", target.join("target"))?;
            defaults.clear();
            candidate_inputs(src, &target, &mut defaults, &files, Some(u64::MAX))?;
            assert_eq!(
                defaults[OsStr::new("CARGO_TARGET_DIR")],
                src.join("cargo-output")
            );
        }
        assert_eq!(fs::read_to_string(shared.join("marker"))?, "keep");
        Ok(())
    }
}

#[cfg(test)]
mod verification_plan {
    use super::*;

    fn task() -> Value {
        json!({"change":"books","goal":"Save a book","scenarios":["Retry","Save"],
            "adaptive":{"inputs":{"files":["apps/web/src/books.ts","apps/backend/src/domain/book.rs"]}}})
    }

    #[test]
    fn map_each_criterion_before_implementation() -> Result<()> {
        let root = tempfile::tempdir()?;
        let docs = root.path().join("changes/books");
        fs::create_dir_all(&docs)?;
        fs::write(
            docs.join("proposal.md"),
            "### Scenario: Save\n- Fixture: Empty shelf\n- Evidence: Book appears\n### Scenario: Retry\n~~~\n- Fixture: Sample only\n~~~\n- Fixture: Lost reply\n",
        )?;
        let mut state = task();
        prepare_plan(&mut state, root.path())?;
        let plan = &state["verificationPlan"];
        assert_eq!(plan["criteria"][0]["criterion"], "Retry");
        assert_eq!(plan["criteria"][0]["fixture"], "Lost reply");
        assert_eq!(plan["criteria"][0]["evidence"], "Passing scenario result");
        assert_eq!(plan["criteria"][1]["fixture"], "Empty shelf");
        assert_eq!(plan["criteria"][1]["check"], "[books] Save");
        assert_eq!(plan["criteria"][1]["evidence"], "Book appears");
        assert_eq!(plan["groups"], json!(["web", "rust", "browser"]));
        Ok(())
    }

    #[test]
    fn reconcile_checks_without_dropping_criteria() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut state = task();
        prepare_plan(&mut state, root.path())?;
        let original = state.clone();
        let mut actor = json!({});
        let mut plan = focused_plan(
            "product",
            &state,
            vec!["apps/web/src/books.ts".into()],
            false,
        );
        record_selection(&state, &mut actor, &plan);
        assert_eq!(actor["checkChanges"]["removed"], json!(["rust"]));
        assert_eq!(actor["checkChanges"]["selected"], json!(["web", "browser"]));
        assert_eq!(actor["checkChanges"]["reason"], plan.reason);
        plan.live = true;
        record_selection(&state, &mut actor, &plan);
        assert_eq!(actor["checkChanges"]["reason"], plan.reason);
        plan.reason = "Changed areas — web".into();
        record_selection(&state, &mut actor, &plan);
        assert_eq!(
            actor["checkChanges"]["reason"],
            "Changed areas — web · Browser required for application proof"
        );
        plan.level = "full";
        plan.reason = "Explicit full or release verification".into();
        record_selection(&state, &mut actor, &plan);
        assert_eq!(actor["checkChanges"]["added"], json!(["full"]));
        assert_eq!(
            actor["checkChanges"]["removed"],
            original["verificationPlan"]["groups"]
        );
        assert_eq!(state, original);
        assert_eq!(
            state["verificationPlan"]["criteria"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let mut legacy = json!({});
        record_selection(&task(), &mut legacy, &plan);
        assert!(legacy.get("checkChanges").is_none());
        Ok(())
    }
}
