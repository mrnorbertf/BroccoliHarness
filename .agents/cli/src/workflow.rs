mod adaptive;
mod assignment;
mod assignments;
mod batch;
mod capacity;
pub(crate) use capacity::probe_writer;
mod cards;
pub(crate) mod check;
mod handoff;
mod runtime;
mod stages;
mod ui;
use crate::{revision, roadmap};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{collections::HashSet, fs, path::Path};

fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn has(v: &V, key: &str) -> bool {
    list(v).iter().any(|s| s == key)
}
fn yaml(path: &str) -> Result<V> {
    ensure!(
        fs::symlink_metadata(path)?.is_file(),
        "Expected a regular file"
    );
    serde_saphyr::from_str(&fs::read_to_string(path)?)
        .with_context(|| format!("Cannot read {path}"))
}
fn role_dir() -> &'static str {
    crate::plan::role_dir(Path::new("."))
}
fn extensions(root: &Path) -> Result<crate::plan::Extensions> {
    crate::plan::resolve_extensions(&crate::plan::Project(root))
}
fn task_stages(state: &V) -> Result<Vec<String>> {
    let base = state["route"].as_str().context("Invalid route")?;
    let Some(name) = state["workflow"].as_str() else {
        return route(base);
    };
    if state["status"] == "done"
        && let Some(owners) = state["workflowOwners"].as_object()
    {
        return Ok(owners.keys().cloned().collect());
    }
    let ext = extensions(Path::new("."))?;
    let selected = ext
        .workflows
        .get(name)
        .filter(|entry| entry.base == base && state["extensionDigest"] == ext.digest)
        .context("Workflow extension changed. Restore the pinned configuration before resuming.")?;
    Ok(selected.stages.clone())
}
pub(crate) fn pinned(state: &V, root: &Path) -> Result<()> {
    if state["workflow"].is_string() {
        ensure!(
            extensions(root)?.digest == state["extensionDigest"],
            "Task tree extension inputs differ from the selected workflow"
        );
    }
    Ok(())
}
fn role_path(role: &str) -> Result<String> {
    if Path::new(".broccoli/roles").exists()
        && let Some(path) = extensions(Path::new("."))?.roles.get(role)
    {
        return Ok(path.clone());
    }
    Ok(format!("{}/{role}.toml", role_dir()))
}
fn stage_path(stage: &str) -> Result<String> {
    if Path::new(".broccoli/stages").exists()
        && extensions(Path::new("."))?.owners.contains_key(stage)
    {
        return Ok(format!(".broccoli/stages/{stage}/CONTEXT.md"));
    }
    Ok(format!(".agents/stages/{stage}/CONTEXT.md"))
}
fn owner(stage: &str) -> Result<String> {
    ensure!(
        !stage.is_empty() && stage.bytes().all(|c| c.is_ascii_lowercase()),
        "Invalid stage ID"
    );
    if Path::new(".broccoli/stages").exists()
        && let Some(role) = extensions(Path::new("."))?.owners.get(stage)
    {
        return Ok(role.clone());
    }
    let text = fs::read_to_string(format!(".agents/stages/{stage}/CONTEXT.md"))?;
    let role = text
        .split_once(&format!("{}/", role_dir()))
        .and_then(|(_, s)| s.split_once(".toml"))
        .map(|(s, _)| s)
        .context("No stage owner")?;
    ensure!(
        role.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && Path::new(&format!("{}/{role}.toml", role_dir())).exists(),
        "No role for {stage}"
    );
    Ok(role.to_owned())
}
fn route(name: &str) -> Result<Vec<String>> {
    let required = match name {
        "feature" => "discovery requirements design implement verify deliver",
        "improvement" => "discovery baseline design implement verify deliver",
        "bugfix" => "diagnose design implement verify deliver",
        "research" => "discovery collect compare findings",
        _ => bail!("Routes: feature, improvement, bugfix, research"),
    };
    let stages: Vec<String> =
        serde_json::from_value(yaml(&format!(".agents/workflows/{name}.yaml"))?["stages"].take())?;
    ensure!(
        !stages.is_empty() && stages.iter().collect::<HashSet<_>>().len() == stages.len(),
        "Empty route or duplicate stage"
    );
    for s in &stages {
        owner(s)?;
    }
    let expected: Vec<_> = required.split_whitespace().collect();
    ensure!(
        stages.first().map(String::as_str) == expected.first().copied()
            && stages.last().map(String::as_str) == expected.last().copied()
            && stages
                .iter()
                .map(String::as_str)
                .filter(|s| expected.contains(s))
                .eq(expected.iter().copied()),
        "Route {name} requires this order {}",
        expected.join(" → ")
    );
    ensure!(
        name == "research" || stages[stages.len() - 2] == "verify",
        "Required verify → deliver"
    );
    Ok(stages)
}
fn roles(stage: &str, s: &V) -> Result<()> {
    println!("Stage owner {}", role_path(&owner(stage)?)?);
    for (role, at, description) in [
        (
            "explorer",
            "discovery diagnose collect",
            "find the owner, writes and tests",
        ),
        (
            "contract",
            "verify compare",
            "compare versions of API, consumers and MCP",
        ),
        (
            "reviewer",
            "verify",
            "review requirements, risks and implementation",
        ),
        ("release", "deliver", "check release readiness and rollback"),
    ] {
        if !at.split_whitespace().any(|x| x == stage)
            || role == "explorer" && s["route"] == "research" && stage != "collect"
        {
            continue;
        }
        let required = has(&s["roles"], role);
        if role == "contract"
            && !required
            && !list(&s["scope"]).is_empty()
            && !has(&s["scope"], "api")
            && !has(&s["scope"], "mcp")
        {
            continue;
        }
        println!(
            "{} {}/{role}.toml — {description}",
            if required { "required" } else { "optional" },
            role_dir()
        );
    }
    Ok(())
}
fn selected(reg: &V, id: &str) -> bool {
    reg.get("selection").is_none() || has(&reg["selection"], id)
}
fn skills(stage: &str, scope: &V, reg: &V) -> Result<()> {
    if list(scope).is_empty() {
        return Ok(());
    }
    let ui = ["ui", "landing", "visualize", "native"]
        .iter()
        .any(|s| has(scope, s));
    let mut found = false;
    if selected(reg, "broccoli-ai")
        && (has(scope, "ai") || has(scope, "mcp"))
        && !matches!(stage, "deliver" | "findings")
    {
        println!(".agents/skills/broccoli-ai/SKILL.md");
        found = true
    }
    for (id, v) in reg["skills"]
        .as_object()
        .context("Invalid skill-sources.yaml")?
    {
        if id == "broccoli-web-design-guidelines" && has(scope, "native") && !has(scope, "web") {
            continue;
        }
        if has(&v["stages"], stage)
            && list(&v["scopes"])
                .iter()
                .any(|k| list(scope).contains(k) || ui && k == "ui")
        {
            println!(".agents/skills/{id}/SKILL.md");
            found = true
        }
    }
    if Path::new(".broccoli/skills").exists() {
        for skill in extensions(Path::new("."))?.skills {
            if skill.stages.iter().any(|name| name == stage)
                && skill
                    .scopes
                    .iter()
                    .any(|name| has(scope, name) || ui && name == "ui")
            {
                println!("{}", skill.path);
                found = true;
            }
        }
    }
    if !found {
        println!("No extra skills for this stage")
    }
    if ui {
        if found {
            println!("Read the routed UI skills in full and apply them to the affected surfaces.")
        }
        if matches!(stage, "design" | "findings" | "verify") {
            println!("{}", ui::instructions(stage));
        }
    }
    Ok(())
}
fn next(id: &str, s: &V, reg: &V) -> Result<()> {
    let stage = s["stage"].as_str().context("Invalid stage")?;
    let mode = s["mode"].as_str().unwrap_or("auto");
    if mode == "solo" && list(&s["roles"]).is_empty() {
        let lead = list(&s["history"])
            .iter()
            .rev()
            .take_while(|e| matches!(e["action"].as_str(), Some("work" | "finish" | "cancel")))
            .find(|e| e["agent"] == "lead");
        if s["status"] == "blocked" {
            println!(
                "solo · resolve the blocker, then use pnpm workflow resume {id} \"Resolution\""
            )
        } else if lead.is_some_and(|e| e["action"] == "work") {
            println!("solo · finish or cancel the open lead assignment before advancing")
        } else {
            println!(
                "solo · after this stage use pnpm workflow {} {id} \"Result\" · no assignments",
                if stage == "verify" { "verify" } else { "pass" }
            )
        }
    } else {
        let role = owner(stage)?;
        if mode == "auto" {
            let size = s["size"].as_str().unwrap_or("medium");
            let accepted = list(&s["history"])
                .iter()
                .filter(|e| e["action"] == "finish" && e["agent"] != "lead")
                .filter_map(|e| e["agent"].as_str())
                .collect::<HashSet<_>>()
                .len();
            let (goal, guide) = match size {
                "large" => (2, "split work and reserve independent verification"),
                "medium" => (1, "delegate a substantive task early"),
                _ => (0, "lead handles focused work"),
            };
            println!("auto · {size} · {role} · {guide}");
            if accepted < goal {
                let act = if role == "lead" {
                    "plan the next independent assignment".to_string()
                } else {
                    format!("delegate to broccoli_{role}")
                };
                println!(
                    "Auto · {accepted}/{goal} specialist results recorded · {act}. Record why if unavailable."
                )
            }
        } else {
            let act = if mode == "solo" {
                "lead only".into()
            } else if role == "lead" {
                "lead".into()
            } else {
                format!("start subagent broccoli_{role}")
            };
            println!("{mode} · {role} · {act}")
        }
        roles(stage, s)?;
    }
    skills(stage, &s["scope"], reg)
}
fn validate(s: &V, stages: &[String]) -> Result<()> {
    let mode = s["mode"].as_str().context("Missing mode")?;
    ensure!(
        matches!(mode, "auto" | "team" | "solo"),
        "Modes: solo, auto, team"
    );
    if let Some(size) = s.get("size") {
        ensure!(
            (mode == "auto" && matches!(size.as_str(), Some("small" | "medium" | "large")))
                || (mode == "solo" && size == "small"),
            "Use --size small, medium or large with Auto, or small with Solo"
        );
    }
    assignments::validate_roles(s, stages)?;
    ensure!(
        stages.iter().any(|st| s["stage"] == *st),
        "Check the checkpoint and route version"
    );
    Ok(())
}
pub fn native(args: &[String]) -> Result<bool> {
    let action = args.first().map(String::as_str).unwrap_or("");
    if std::env::var_os("BROCCOLI_STAGE_WORKER").is_some_and(|x| !x.is_empty()) {
        ensure!(
            matches!(action, "check" | "roles" | "skills" | "handoff" | "status"),
            "Stage workers cannot advance workflows"
        );
    }
    if action == "run" {
        runtime::run(args)?;
        return Ok(true);
    }
    if matches!(action, "card" | "reflect") {
        cards::run(args)?;
        return Ok(true);
    }
    if matches!(
        action,
        "work" | "finish" | "cancel" | "event" | "block" | "resume" | "observe"
    ) {
        return assignment::run(args);
    }
    if matches!(
        action,
        "start"
            | "pass"
            | "focused"
            | "verify"
            | "reverify"
            | "report"
            | "back"
            | "reclassify"
            | "replan"
    ) {
        return stages::run(args);
    }
    if action == "series" {
        let ids = &args[1..];
        let valid = regex::Regex::new(r"^[a-z][a-z0-9-]{0,62}$")?;
        let ordered = ids.iter().collect::<std::collections::BTreeSet<_>>();
        ensure!(
            (2..=32).contains(&ids.len())
                && ordered.len() == ids.len()
                && ids.iter().all(|id| valid.is_match(id)),
            "workflow series requires 2–32 distinct task IDs"
        );
        let _guards = ordered
            .into_iter()
            .map(|id| assignment::lock(id, action))
            .collect::<Result<Vec<_>>>()?;
        crate::worktree::series(ids)?;
        return Ok(true);
    }
    if action == "batch" {
        return batch::run(args);
    }
    if action == "quick" {
        return crate::verification::quick(args);
    }
    if action == "merge" {
        ensure!(
            args.len() == 2 && regex::Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(&args[1]),
            "workflow merge ID"
        );
        let _guard = assignment::lock(&args[1], action)?;
        let (_, s) = roadmap::load_task(Path::new("."), &args[1])?;
        return crate::worktree::merge(&s);
    }
    if action == "cleanup" {
        if args.len() == 1 {
            crate::worktree::sweep()?
        } else {
            ensure!(
                args.len() == 2 && regex::Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(&args[1]),
                "workflow cleanup ID"
            );
            let (_, s) = roadmap::load_task(Path::new("."), &args[1])?;
            crate::worktree::cleanup(&s)?;
        }
        return Ok(true);
    }
    if action == "check" {
        check::run()?;
        return Ok(true);
    }
    if action == "migrate" {
        ensure!(args.len() == 1, "workflow migrate");
        roadmap::migrate()?;
        return Ok(true);
    }
    if action == "debt" {
        ensure!(args.len() == 1, "workflow debt");
        println!("{}", serde_json::to_string_pretty(&roadmap::debt()?)?);
        return Ok(true);
    }
    if !matches!(action, "status" | "handoff" | "roles" | "skills") {
        return Ok(false);
    }
    let id = args
        .get(1)
        .context("Expected a task slug. See .agents/CONTEXT.md")?;
    let registry = yaml(".agents/skill-sources.yaml")?;
    if !matches!(action, "status" | "handoff") {
        ensure!(
            args.len() <= 3 && (action == "roles" || args.len() == 3),
            "Unexpected scope arguments"
        );
        let scope: Vec<_> = args
            .get(2)
            .map(|v| v.split(',').collect())
            .unwrap_or_default();
        let allowed = crate::plan::extension_scopes(Path::new("."))?;
        ensure!(
            scope.iter().all(|name| allowed.iter().any(|v| v == name)),
            "Invalid scope"
        );
        ensure!(
            ["feature", "improvement", "bugfix", "research"]
                .iter()
                .map(|n| route(n))
                .collect::<Result<Vec<_>>>()?
                .iter()
                .any(|r| r.contains(id))
                || extensions(Path::new("."))?.owners.contains_key(id),
            "Unknown stage"
        );
        if action == "roles" {
            roles(id, &json!({"scope":scope}))?
        } else {
            skills(id, &json!(scope), &registry)?
        }
        return Ok(true);
    }
    ensure!(
        regex::Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(id),
        "Expected a task slug. See .agents/CONTEXT.md"
    );
    let path = format!(".work/{id}.yaml");
    ensure!(
        fs::symlink_metadata(&path)?.is_file(),
        "Expected a regular file"
    );
    let raw = fs::read_to_string(path)?;
    let mut state: V = serde_saphyr::from_str(&raw)?;
    ensure!(
        state["version"] == 1 && state["change"] == *id && state["history"].is_array(),
        "Invalid checkpoint"
    );
    let closed = state["status"] == "done";
    let stages = task_stages(&state)?;
    ensure!(
        stages.iter().any(|x| state["stage"] == *x),
        "Check the checkpoint and route version"
    );
    let implicit = state["mode"].is_null();
    if implicit {
        state["mode"] = json!("auto");
    }
    ensure!(
        matches!(state["mode"].as_str(), Some("team" | "auto" | "solo")),
        "Modes: solo, auto, team"
    );
    validate(&state, &stages)?;
    let legacy = roadmap::legacy_issue(&state)?;
    let root = if closed {
        std::env::current_dir()?
    } else {
        revision::task_dir(&state, action == "handoff")?
    };
    if !closed {
        pinned(&state, &root)?;
    }
    let sha = if closed {
        state["revision"].as_str().unwrap_or("").to_string()
    } else {
        revision::revision(&root)?
    };
    if let Ok(expected) = std::env::var("BROCCOLI_EXPECT") {
        let actual = json!([list(&state["history"]).len(), sha]).to_string();
        ensure!(
            expected.is_empty() || expected == actual,
            "Checkpoint or candidate changed"
        )
    }
    if action == "handoff" {
        handoff::show(&state, &args[2..], &root, &sha, &registry)?;
        return Ok(true);
    }
    if let Some(issue) = legacy {
        println!(
            "Legacy · {issue} · workflow {} {id} Reason",
            if closed { "reverify" } else { "resume" }
        )
    } else if closed && let Some(issue) = roadmap::completion_issue(&state)? {
        bail!("{issue}")
    } else if closed {
        crate::worktree::cleanup(&state)?;
    }
    if implicit {
        println!("{}", serde_saphyr::to_string(&state)?);
    } else {
        println!("{raw}");
    }
    match roadmap::hint(id) {
        Ok(hint) => show_goal(&registry, hint),
        Err(e) => eprintln!("{e}"),
    }
    if !closed {
        next(id, &state, &registry)?
    }
    if state["revision"] != sha || sha.contains("dirty") || sha == "uncommitted" {
        println!("Compare inputs and results with current files: {sha}")
    }
    Ok(true)
}

pub(crate) fn integration(state: &V, cwd: &Path, sha: &str, accepted: &V) -> Result<bool> {
    integration_run(state, cwd, sha, accepted, None)
}

pub(crate) fn integration_run(
    original: &V,
    cwd: &Path,
    sha: &str,
    accepted: &V,
    batch: Option<&crate::verification::Batch>,
) -> Result<bool> {
    let mut state = original.clone();
    let id = state["change"]
        .as_str()
        .context("Invalid checkpoint")?
        .to_owned();
    let stage = state["stage"].as_str().context("Missing stage")?.to_owned();
    let manual = list(&accepted["scenarios"])
        .iter()
        .filter(|row| row["status"] == "manual")
        .map(|row| {
            let observation = row["observation"]
                .as_str()
                .context("Missing manual observation")?;
            Ok(row["name"].as_str().map_or_else(
                || observation.to_owned(),
                |name| format!("{name}={observation}"),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut row = json!({"at":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true),"stage":stage,"action":"integration"});
    let request = crate::verification::Request {
        force: true,
        batch,
        manual: &manual,
        ..Default::default()
    };
    let Some((passed, detail, kind)) =
        crate::verification::verify(&mut state, &mut row, cwd, sha, "Integration CI", request)?
    else {
        return Ok(false);
    };
    if let Some(batch) = batch {
        ensure!(
            !passed || (row["isolated"] == true && row["verification"]["level"] == "full"),
            "Expected isolated full series verification"
        );
        ensure!(
            !passed || row["evidence"].is_string() || row["sharedFrom"].is_string(),
            "Missing series evidence"
        );
        // Keep combined failures and retry metadata local to the history entry.
        state.clone_from(original);
        // Single-task integration events are required to match the individual tip.
        row["action"] = json!("series");
        row["series"] = json!({"ids":batch.ids,"key":batch.key});
    }
    row["revision"] = json!(sha);
    row["status"] = json!(if passed { "active" } else { "blocked" });
    row["result"] = if batch.is_some() {
        json!(detail)
    } else {
        json!(format!("Integration CI {kind}"))
    };
    state["history"]
        .as_array_mut()
        .context("Missing history")?
        .push(row);
    let movement = if passed || batch.is_some() {
        None
    } else {
        let change = roadmap::transition(&mut state, "back", &stage)?;
        state["status"] = json!("blocked");
        state["stage"] = json!("verify");
        state["next"] = json!("Resolve failed integration and retry full verification");
        change
    };
    assignment::commit(&format!(".work/{id}.yaml"), &state, movement)?;
    crate::report::write(&state)?;
    ensure!(passed, "Full CI must pass before merging");
    Ok(true)
}

fn show_goal(registry: &V, hint: String) {
    let skill = ".agents/skills/broccoli-roadmap/SKILL.md";
    if selected(registry, "broccoli-roadmap") && Path::new(skill).exists() {
        print!("{skill} ")
    }
    println!("{hint}")
}
