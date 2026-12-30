use super::*;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub(super) fn ui_baseline(root: &Path) -> Result<String> {
    fn scan(root: &Path, dir: &Path, hash: &mut Sha256) -> Result<()> {
        let mut entries = fs::read_dir(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        })?
        .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for entry in entries {
            let path = dir.join(entry.file_name());
            let file_type = entry.file_type()?;
            if file_type.is_dir()
                && !matches!(
                    entry.file_name().to_str(),
                    Some(
                        "node_modules"
                            | ".git"
                            | "dist"
                            | "target"
                            | ".work"
                            | ".next"
                            | "coverage"
                            | "playwright-report"
                            | "test-results"
                            | "vendor"
                    )
                )
            {
                scan(root, &path, hash)?
            }
            if !file_type.is_file() {
                continue;
            }
            let name = path.strip_prefix(root)?.to_string_lossy();
            let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
            if matches!(ext, "jsx" | "tsx" | "js" | "ts")
                && path.file_stem().is_some_and(|s| {
                    s.to_string_lossy().ends_with(".spec") || s.to_string_lossy().ends_with(".test")
                })
            {
                continue;
            }
            let local = name.strip_prefix("templates/product/").unwrap_or(&name);
            if matches!(
                ext,
                "jsx" | "tsx" | "css" | "scss" | "less" | "html" | "vue" | "svelte" | "astro"
            ) || ext == "js"
                && (local.starts_with("apps/web/src/")
                    || local.starts_with(".agents/dashboard/src/"))
            {
                hash.update(serde_json::to_string(&name)?);
                hash.update(fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut h = Sha256::new();
    scan(root, root, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
pub(super) fn unassigned(history: &[V]) -> bool {
    let mut seen = HashSet::new();
    history
        .iter()
        .rev()
        .take_while(|e| matches!(e["action"].as_str(), Some("work" | "finish" | "cancel")))
        .all(|e| !seen.insert(e["agent"].as_str()) || e["action"] != "work")
}
fn parse_start(args: &[String]) -> Result<Option<(V, bool)>> {
    ensure!(
        args.len() >= 4 && args.len().is_multiple_of(2),
        "Expected workflow start ID ROUTE GOAL and option pairs"
    );
    let id = &args[1];
    let goal = &args[3];
    let mut s = json!({"version":1,"acceptanceVersion":1,"change":id,"route":args[2],"history":[]});
    let mut isolate = true;
    let mut seen = HashSet::new();
    let adaptive = args[2] == "adaptive";
    let mut inputs = json!({});
    let mut options = vec![goal.clone(), format!("--id={id}")];
    for [key, value] in args[4..].as_chunks::<2>().0 {
        ensure!(
            seen.insert(key) && !value.is_empty(),
            "Invalid or duplicate {key}"
        );
        match key.as_str() {
            "--worktree" => {
                ensure!(value == "off", "Expected --worktree off once");
                isolate = false;
                continue;
            }
            "--mode" | "--size" => s[&key[2..]] = json!(value),
            "--scope" | "--roles" => {
                let mut names = value.split(',').collect::<Vec<_>>();
                if key == "--scope" {
                    let allowed = crate::plan::extension_scopes(Path::new("."))?;
                    ensure!(
                        names.iter().all(|x| allowed.iter().any(|k| k == x)),
                        "Invalid scope"
                    );
                    let mut seen = HashSet::new();
                    names.retain(|scope| seen.insert(*scope));
                    if names
                        .iter()
                        .any(|name| matches!(*name, "native" | "landing" | "visualize"))
                        && !names.contains(&"ui")
                    {
                        names.push("ui");
                    }
                }
                s[&key[2..]] = json!(names);
            }
            "--files" | "--workflow" | "--route" | "--model" | "--models" | "--planning-model"
            | "--effort" | "--source" | "--reason" | "--max-agents"
                if adaptive =>
            {
                let field = match key.as_str() {
                    "--planning-model" => "planningModel",
                    "--max-agents" => "maxAgents",
                    _ => &key[2..],
                };
                inputs[field] = if field == "files" {
                    json!(value.split(',').collect::<Vec<_>>())
                } else {
                    json!(value)
                };
            }
            _ => return Ok(None),
        }
        options.push(format!("{key}={value}"))
    }
    if adaptive {
        for name in ["mode", "size"] {
            if let Some(v) = s.get(name) {
                inputs[name] = v.clone()
            }
        }
        let result = crate::plan::preview(&options, &std::env::current_dir()?)?;
        let blockers = list(&result["blockers"]);
        ensure!(
            blockers.is_empty(),
            "{}",
            blockers
                .iter()
                .filter_map(V::as_str)
                .collect::<Vec<_>>()
                .join(". ")
        );
        if !result["workflow"].is_null() {
            s["workflow"] = result["workflow"].clone();
            s["extensionDigest"] = result["extensionDigest"].clone();
        }
        s["goal"] = json!(goal);
        s["route"] = result["route"].clone();
        s["mode"] = result["mode"].clone();
        for (name, field) in [("scope", "scopes"), ("roles", "roles")] {
            if !list(&result[field]).is_empty() {
                s[name] = result[field].clone()
            }
        }
        s.as_object_mut().context("Invalid state")?.remove("size");
        if result["mode"] == "auto"
            || result["mode"] == "solo" && result["risk"] == "low" && result["size"] == "small"
        {
            s["size"] = result["size"].clone()
        }
        let mut plan = json!({"inputs":inputs,"risk":result["risk"],"gates":result["gates"],"agents":result["agents"],"skills":result["skills"],"effective":{"route":result["route"],"mode":result["mode"],"size":result["size"]}});
        for key in ["recommendation", "deviations"] {
            if let Some(v) = result.get(key) {
                plan[key] = v.clone()
            }
        }
        s["adaptive"] = plan;
    }
    if s["mode"].is_null() {
        s["mode"] = json!("auto")
    }
    if s["mode"] == "auto" && s["size"].is_null() {
        s["size"] = json!("medium")
    }
    let stages = task_stages(&s)?;
    if s["workflow"].is_string() {
        s["workflowOwners"] = json!({});
        for stage in &stages {
            s["workflowOwners"][stage] = json!(owner(stage)?);
        }
    }
    s["stage"] = json!(stages[0]);
    validate(&s, &stages)?;
    let compact = s["mode"] == "solo"
        && s["size"] == "small"
        && s["route"] != "research"
        && s["roles"].is_null()
        && list(&s["scope"])
            .iter()
            .all(|v| matches!(v.as_str(), Some("backend" | "web" | "vite" | "e2e")))
        && stages.len() == if s["route"] == "bugfix" { 5 } else { 6 };
    if compact {
        s["stage"] = json!("implement")
    } else if s["mode"] == "solo" {
        s.as_object_mut().context("Invalid state")?.remove("size");
    }
    if s["route"] != "research" {
        s["scenarios"] = json!([])
    }
    s["goal"] = json!(goal.trim());
    Ok(Some((s, isolate)))
}
fn review_expectations(state: &V, sha: &str, digest: &str, reason: Option<&String>) -> Result<V> {
    let reason=reason.filter(|value|value.trim().encode_utf16().count()>=12).context("Tests changed after failure. Explain why with --expectation-change before --manual or --full")?;
    let mut review = state.clone();
    if review["roles"].is_null() {
        review["roles"] = json!([]);
    }
    if !has(&review["roles"], "reviewer") {
        review["roles"]
            .as_array_mut()
            .context("Invalid roles")?
            .push(json!("reviewer"));
    }
    if review["recovery"].is_null() {
        review["recovery"] = json!({"kind":"expectations"});
    }
    assignments::check(&review, sha)?;
    let history = list(&state["history"]);
    let mut seen = HashSet::new();
    let approved = Regex::new(r"(?i)^requirements-preserved\s+.{12,}")?;
    let reviewer=history.iter().rev().take_while(|e|matches!(e["action"].as_str(),Some("work"|"finish"|"cancel"))).find(|row|{
        let Some(agent)=row["agent"].as_str() else {return false;};
        seen.insert(agent) && agent!="lead" && row["role"]=="reviewer" &&
        row["action"]=="finish" && row["revision"]==sha && !history.iter().any(|old|old["agent"]==agent && old["role"]=="implementer") &&
        row["result"].as_str().is_some_and(|value|approved.is_match(value))
    }).context("Independent reviewer must finish with requirements-preserved and explain the original requirement")?;
    Ok(
        json!({"original":state["failedExpectations"],"digest":digest,"reason":reason,"reviewer":reviewer["agent"],"review":reviewer["result"]}),
    )
}
pub(super) fn run(args: &[String]) -> Result<bool> {
    transition(args, None, None)
}
pub(super) fn pass_event(id: &str, event: V) -> Result<bool> {
    let note = event["result"]
        .as_str()
        .context("Expected a client result")?
        .to_owned();
    transition(&["pass".into(), id.into(), note], Some(event), None)
}
pub(super) fn transition(
    args: &[String],
    mut event: Option<V>,
    batch: Option<&crate::verification::Batch>,
) -> Result<bool> {
    let action = args[0].as_str();
    let mut force =
        action == "verify" && args.len() > 3 && args.last().is_some_and(|arg| arg == "--full");
    let args = if force { &args[..args.len() - 1] } else { args };
    let mut args = args;
    let mut manual = vec![];
    while action == "verify" && args.len() >= 5 && args[args.len() - 2] == "--manual" {
        manual.push(args[args.len() - 1].clone());
        args = &args[..args.len() - 2];
    }
    manual.reverse();
    let reason = if action == "verify"
        && args.len() >= 5
        && args[args.len() - 2] == "--expectation-change"
    {
        let reason = args.last();
        args = &args[..args.len() - 2];
        reason
    } else {
        None
    };
    let start = action == "start";
    if start && args.len() < 4 {
        return Ok(false);
    }
    let id = args.get(1).context("Expected a task slug")?;
    ensure!(
        Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(id),
        "Expected a task slug"
    );
    let path = format!(".work/{id}.yaml");
    if action == "report" {
        ensure!(args.len() == 2, "workflow report ID");
        let (_, mut state) = roadmap::load_task(Path::new("."), id)?;
        if state["mode"].is_null() {
            state["mode"] = json!("auto");
        }
        validate(&state, &task_stages(&state)?)?;
        crate::report::write(&state)?;
        return Ok(true);
    }
    let model = if action == "replan" && args.len() == 5 && args[3] == "--planning-model" {
        Some(args[4].as_str())
    } else {
        None
    };
    let focused = action == "focused";
    let passing = matches!(action, "pass" | "verify");
    let recovery = action == "back" && args.len() == 6;
    let supplied_design = passing && args.len() == 5 && args[3] == "--ds";
    if !start
        && model.is_none()
        && !recovery
        && !supplied_design
        && args.len()
            != if action == "back" {
                4
            } else if focused {
                2
            } else {
                3
            }
    {
        return Ok(false);
    }
    let note = if focused {
        "Focused checks"
    } else {
        args[if start || action == "back" { 3 } else { 2 }].trim()
    };
    ensure!(
        !note.is_empty(),
        "Pass the goal, evidence or reason and next action as one argument"
    );
    fs::create_dir_all(".work")?;
    let writer_action = if event.is_some() { "event" } else { action };
    let _guard = assignment::lock(id, writer_action)?;
    let (mut state, isolate) = if start {
        ensure!(
            PathBuf::from(&path).symlink_metadata().is_err(),
            "Task already exists"
        );
        let Some(v) = parse_start(args)? else {
            return Ok(false);
        };
        v
    } else {
        (roadmap::load_task(Path::new("."), id)?.1, false)
    };
    if state["mode"].is_null() {
        state["mode"] = json!("auto");
    }
    let stages = task_stages(&state)?;
    validate(&state, &stages)?;
    let stage = state["stage"].as_str().context("Missing stage")?.to_owned();
    let index = stages
        .iter()
        .position(|x| x == &stage)
        .context("Invalid stage")?;
    let closed = state["status"] == "done";
    let reopen = action == "reverify";
    let restart = reopen || action == "resume";
    let mut target = if action == "back" {
        args[2].clone()
    } else {
        String::new()
    };
    let mut legacy = None;
    if restart {
        let reason = roadmap::legacy_issue(&state)?.context("Expected a legacy checkpoint")?;
        ensure!(
            if reopen {
                closed && index + 1 == stages.len()
            } else {
                matches!(state["status"].as_str(), Some("blocked" | "active"))
            },
            "Reverify requires a delivered legacy task. Resume unfinished work instead."
        );
        ensure!(
            unassigned(list(&state["history"])),
            "Finish or cancel outstanding assignments before resuming"
        );
        target = if stage == "deliver" {
            "verify".into()
        } else {
            stage.clone()
        };
        if has(&state["scope"], "ui")
            && let Some(design) = stages.iter().position(|st| st == "design")
            && stages[design + 1..].contains(&target)
        {
            target = "design".into();
        }
        state["acceptanceVersion"] = json!(1);
        for key in ["qa", "batchIds"] {
            state
                .as_object_mut()
                .context("Invalid checkpoint")?
                .remove(key);
        }
        if state["route"] == "research" {
            state["legacyResearch"] = json!(true);
        } else {
            if state["scenarios"].is_null() {
                state["scenarios"] = json!([]);
            }
            if reopen {
                state["legacyRecheck"] = json!(true);
            }
        }
        legacy = Some(json!({"reason":reason,"action":action}));
    }
    let action = if restart { "back" } else { action };
    if closed && action != "back" {
        let sha = state["revision"].as_str().context("Missing revision")?;
        assignment::check_expected(&state, sha)?;
        if !assignment::client_event(
            &mut json!({}),
            event.as_mut().context("Route completed")?,
            &state,
            sha,
        )? {
            println!("Already recorded");
            return Ok(true);
        }
        bail!("Route completed");
    }

    let missing = !state["worktree"].is_null() && !Path::new(&format!(".work/trees/{id}")).exists();
    let replace = (action == "back" && missing) || (reopen && state["worktree"].is_null());
    ensure!(
        start || !missing || replace,
        "Missing task worktree. Restore it or use workflow back"
    );
    let root = if closed || replace {
        std::env::current_dir()?
    } else {
        revision::task_dir(&state, true)?
    };
    if !start {
        pinned(&state, &root)?;
    }
    let mut sha = if closed {
        state["revision"]
            .as_str()
            .context("Missing revision")?
            .to_owned()
    } else {
        revision::revision(&root)?
    };
    assignment::check_expected(&state, &sha)?;
    if focused {
        ensure!(
            state["status"] == "active" && matches!(stage.as_str(), "implement" | "verify"),
            "Use workflow quick ID or workflow focused ID during implementation or verification"
        );
        ensure!(
            crate::verification::supports_focused(&state, &root)?,
            "Full CI required. Use workflow verify at verification."
        );
        if !list(&state["qa"]["matches"]).is_empty() {
            state["qa"]["matches"] = json!([]);
            assignment::save(&path, &state)?;
        }
        let (passed, actor) = crate::verification::focused(&mut state, &root, &sha)?
            .context("Verification eligibility changed")?;
        if passed {
            handoff::preview(&mut state, &sha, &actor["scenarios"]);
        }
        assignment::save(&path, &state)?;
        ensure!(passed, "Focused checks failed");
        println!(
            "Focused checks passed in {} ms",
            actor["verification"]["durationMs"]
        );
        return Ok(true);
    }
    let reg = yaml(".agents/skill-sources.yaml")?;
    let mut row = json!({"at":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true),"stage":stage,"action":action});
    // A committed event can be retried after it has already advanced the stage.
    if let Some(ref mut e) = event
        && !assignment::client_event(&mut row, e, &state, &sha)?
    {
        println!("Already recorded");
        return Ok(true);
    }
    if passing {
        ensure!(
            (stage == "verify") == (action == "verify"),
            "For verify use workflow verify, for other stages use pass"
        );
    }
    if action == "verify" && !state["failedExpectations"].is_null() {
        let digest = crate::verification::expectation_digest(&root)?;
        if state["failedExpectations"]["digest"] != digest {
            row["expectationChange"] = review_expectations(&state, &sha, &digest, reason)?;
            state["failedExpectations"]["digest"] = json!(digest);
            force = true;
        }
    }
    if passing && matches!(stage.as_str(), "verify" | "deliver") {
        ensure!(
            crate::verification::supports(&state, &root)?,
            "Cannot verify this candidate. Check the project configuration, Git environment and verification base."
        );
    }
    if let Some(value) = legacy {
        row["legacy"] = value;
    }
    if recovery {
        let flag = &args[4];
        let criterion = &args[5];
        ensure!(
            !closed
                && matches!(stage.as_str(), "verify" | "deliver")
                && ((flag == "--missing" && target == "verify")
                    || (flag == "--defect" && target == "implement"))
                && (if list(&state["scenarios"]).is_empty() {
                    handoff::public(&json!(criterion))
                } else {
                    has(&state["scenarios"], criterion)
                }),
            "Use back ID verify Reason --missing Scenario or back ID implement Reason --defect Scenario"
        );
        ensure!(
            unassigned(list(&state["history"])),
            "Close all assignments, including lead, using finish or cancel"
        );
        if state["roles"].is_null() {
            state["roles"] = json!([]);
        }
        if !has(&state["roles"], "reviewer") {
            state["roles"]
                .as_array_mut()
                .context("Invalid roles")?
                .push(json!("reviewer"));
        }
        if !state["adaptive"].is_null() && !has(&state["adaptive"]["gates"], "reviewer") {
            state["adaptive"]["gates"]
                .as_array_mut()
                .context("Invalid gates")?
                .push(json!("reviewer"));
        }
        state["recovery"] = json!({"kind":&flag[2..],"criterion":criterion,"revision":sha});
        row["recovery"] = state["recovery"].clone();
    }
    if passing {
        adaptive::check(&state, &root)?;
        let mut tail = args[2..].to_vec();
        ui::apply(&mut state, &mut tail, &mut row, &sha, &root)?;
        ensure!(
            tail.len() == 1,
            "Pass the goal, evidence or reason and next action as one argument"
        );
    }
    let mut done = false;
    let mut result = note.to_owned();
    let mut blocked = false;
    let mut verification_outcome = None;
    if matches!(action, "pass" | "verify" | "reclassify" | "replan") {
        ensure!(
            state["status"] == "active",
            "Resolve the blocker first and run resume"
        );
        ensure!(
            unassigned(list(&state["history"])),
            "Close all assignments, including lead, using finish or cancel"
        );
    }
    match action {
        "start" => {}
        "back" => {
            let target = &target;
            ensure!(
                stages[..=index].contains(target),
                "Return only to the current or an earlier stage"
            );
            if state["mode"] == "solo"
                && stages
                    .iter()
                    .take_while(|x| *x != "implement")
                    .any(|x| x == target)
            {
                state
                    .as_object_mut()
                    .context("Invalid state")?
                    .remove("size");
            }
            state["stage"] = json!(target);
        }
        "replan" => {
            let growing = adaptive::replan(&mut state, &root, model)?;
            validate(&state, &stages)?;
            if growing {
                state["stage"] = json!(stages[0])
            } else if stage == "deliver" {
                state["stage"] = json!("verify")
            }
            row["gates"] = state["adaptive"]["gates"].clone();
        }
        "reclassify" => {
            ensure!(
                state["route"] == "bugfix" && stage != "deliver",
                "You can only reclassify a bugfix before deliver"
            );
            row["fromRoute"] = json!("bugfix");
            row["toRoute"] = json!("feature");
            state["route"] = json!("feature");
            for key in ["workflow", "extensionDigest"] {
                state
                    .as_object_mut()
                    .context("Invalid checkpoint")?
                    .remove(key);
            }
            if let Some(inputs) = state
                .get_mut("adaptive")
                .and_then(|v| v.get_mut("inputs"))
                .and_then(V::as_object_mut)
            {
                inputs.remove("workflow");
            }
            if state["mode"] == "solo" {
                state
                    .as_object_mut()
                    .context("Invalid state")?
                    .remove("size");
            }
            if !state["adaptive"].is_null() {
                state["adaptive"]["effective"]["route"] = json!("feature")
            }
            let next = route("feature")?;
            state["stage"] = json!(next[0]);
            validate(&state, &next)?;
        }
        "pass" | "verify" => {
            if action == "verify" && !state["recovery"].is_null() {
                ensure!(
                    force,
                    "Recovery requires workflow verify ID Evidence --full"
                );
                ensure!(
                    !list(&state["history"]).iter().any(|event| {
                        event["recovery"]["kind"] == "defect" && event["revision"] == sha
                    }),
                    "Fix the verified defect before verification"
                );
            }
            assignments::check(&state, &sha)?;
            if matches!(stage.as_str(), "requirements" | "design" | "implement")
                && state["scenarios"].is_array()
            {
                let names = crate::artifacts::scenarios(&root, id)?;
                let approval = if state["route"] == "feature" {
                    "requirements"
                } else {
                    "design"
                };
                ensure!(
                    stage == approval
                        || list(&state["scenarios"]).is_empty()
                        || state["scenarios"] == json!(names),
                    "Scenario titles changed. Return to {approval} with workflow back"
                );
                let late = stage == "implement"
                    && !names.is_empty()
                    && list(&state["scenarios"]).is_empty();
                state["scenarios"] = json!(names);
                if late && state["verificationPlan"].is_object() {
                    crate::verification::refresh_plan_criteria(&mut state, &root)?;
                }
            }
            if let Some(graph) = crate::artifacts::approve(&root, &mut state)? {
                row["graph"] = graph
            }
            if action == "verify" {
                if row["screenshots"].is_array() {
                    ui::archive(Path::new("."), id, &root, &row)?;
                }
                if let Some(batch) = batch {
                    ensure!(
                        state["worktree"].is_null() && batch.revision == sha,
                        "Batch candidate changed"
                    );
                    state["batchIds"] = json!(batch.ids);
                    row["batch"] = json!({"key":batch.key,"content":revision::without_roadmap(&root)?,"roadmap":roadmap::current_digest()?});
                } else {
                    state
                        .as_object_mut()
                        .context("Invalid checkpoint")?
                        .remove("batchIds");
                }
                let (ok, detail, outcome) = crate::verification::verify(
                    &mut state,
                    &mut row,
                    &root,
                    &sha,
                    note,
                    crate::verification::Request {
                        force,
                        manual: &manual,
                        batch,
                        preview: false,
                    },
                )?
                .context("Verification eligibility changed")?;
                if ok && !state["recovery"].is_null() {
                    ensure!(
                        row["isolated"] == true && row["verification"]["level"] == "full",
                        "Recovery requires isolated full CI"
                    );
                }
                if !ok && !row["expectationChange"].is_null() {
                    state["failedExpectations"] = row["expectationChange"]["original"].clone();
                }
                blocked = !ok;
                result = detail;
                verification_outcome = Some(outcome);
            }
            if stage == "deliver" {
                if !state["recovery"].is_null() {
                    let accepted = list(&state["history"])
                        .iter()
                        .rfind(|e| {
                            !matches!(e["action"].as_str(), Some("work" | "finish" | "cancel"))
                        })
                        .context("Missing verification")?;
                    ensure!(
                        accepted["action"] == "verify"
                            && accepted["status"] == "active"
                            && accepted["isolated"] == true
                            && accepted["verification"]["level"] == "full",
                        "Return to verify for fresh independent review and isolated full CI"
                    );
                }
                let verified = list(&state["history"])
                    .iter()
                    .rposition(|v| v["action"] == "verify")
                    .context("Missing verification")?;
                if state["history"][verified]["revision"] != sha
                    && batch::peer_delivery(&state, &state["history"][verified], &root)?
                {
                    sha = state["history"][verified]["revision"]
                        .as_str()
                        .context("Missing verified revision")?
                        .to_owned();
                }
                ensure!(
                    state["history"][verified]["revision"] == sha,
                    "Candidate changed. Return to verify using back"
                );
                ensure!(
                    !state["history"][verified]["application"].is_null()
                        || !crate::verification::application_required(&state, &root)?,
                    "Missing application evidence. Return to verify using back"
                );
                if let Some(issue) = roadmap::delivery_issue(&state, &sha) {
                    bail!("{issue}")
                }
                let graph =
                    crate::artifacts::evidence(&root, &state, &state["history"][verified], &sha)?;
                let old = &state["history"][verified]["evidenceGraph"];
                ensure!(
                    old.is_null() || old["digest"] == graph["digest"],
                    "Evidence graph changed. Return to verify using back"
                );
                state["history"][verified]["evidenceGraph"] = graph;
            }
            if !blocked && matches!(stage.as_str(), "findings" | "verify") {
                row["evidenceGraph"] = crate::artifacts::evidence(&root, &state, &row, &sha)?
            }
            if blocked {
                state["stage"] = json!("verify")
            } else if let Some(next_stage) = stages.get(index + 1) {
                state["stage"] = json!(next_stage)
            } else {
                done = true
            }
        }
        _ => return Ok(false),
    }
    let movement = roadmap::transition(&mut state, action, &stage)?;
    if let Some(change) = &movement
        && stage == "deliver"
        && action == "pass"
        && state["batchIds"].is_array()
    {
        let event = list(&state["history"])
            .iter()
            .rfind(|e| e["action"] == "verify")
            .context("Missing verification")?;
        row["batchMove"] = change.batch_move(&event["batch"]["key"]);
    }
    let moved = movement.is_some();
    let mut guard = None;
    if start || closed || restart || replace {
        if start {
            if let Some(profile) = crate::adopted::read(&std::env::current_dir()?)? {
                state["adoptionBaseline"] = profile;
            }
            crate::worktree::sweep()?;
        }
        if isolate || replace {
            guard = crate::worktree::create(&mut state)?
        }
        let dir = revision::directory(&state)?;
        if start && let Some(baseline) = state.get("adoptionBaseline") {
            let candidate = crate::adopted::read(&dir)?;
            crate::adopted::preserve(Some(baseline), candidate.as_ref())?;
        }
        pinned(&state, &dir)?;
        if start && stage == "implement" {
            state["scenarios"] = json!(crate::artifacts::scenarios(&dir, id)?)
        }
        if start && !has(&state["scope"], "ui") {
            state["uiBaseline"] = json!(ui_baseline(&dir)?);
        }
        sha = revision::revision(&dir)?;
        if restart && !state["worktree"].is_null() && guard.is_none() {
            println!(
                "Preserved task tree. Check for unmerged harness upgrades before verification."
            );
        }
        if start || guard.is_some() {
            state
                .as_object_mut()
                .context("Invalid checkpoint")?
                .remove("implementationBaseline");
            let base = sha.split('+').next().context("Missing Git revision")?;
            state["verificationBase"] = json!(base);
            let (inherited, implementation) = revision::baseline(&dir, base)?;
            if !state["adaptive"].is_null() {
                state["inheritedPaths"] = inherited
            }
            if state["route"] != "research"
                && let Some(hash) = implementation
            {
                state["implementationBaseline"] = json!(hash)
            }
        }
    } else if !state["worktree"].is_null() {
        revision::directory(&state)?;
    }
    if let Ok(thread) = std::env::var("CODEX_THREAD_ID")
        && !thread.is_empty()
    {
        state["session"] = json!(format!("{:x}", Sha256::digest(thread)))
    }
    if matches!(action, "back" | "reclassify" | "replan") {
        state
            .as_object_mut()
            .context("Invalid state")?
            .remove("focused");
    }
    state["revision"] = json!(sha);
    let status = if blocked {
        "blocked"
    } else if done {
        "done"
    } else {
        "active"
    };
    state["status"] = json!(status);
    let current = state["stage"].as_str().context("Missing stage")?.to_owned();
    if state["route"] != "research" && current == "implement" && (start || action == "pass") {
        let directory = revision::task_dir(&state, true)?;
        crate::verification::prepare_plan(&mut state, &directory)?;
    }
    let guide = if blocked {
        result.clone()
    } else if done {
        "—".to_owned()
    } else {
        stage_path(&current)?
    };
    state["next"] = json!(guide);
    if action == "pass"
        && stage == "implement"
        && current == "verify"
        && state["qa"]["revision"] == sha
    {
        let history = list(&state["history"]);
        let attempt = history
            .iter()
            .rposition(|v| !matches!(v["action"].as_str(), Some("work" | "finish" | "cancel")));
        if state["qa"]["attempt"] == json!(attempt) {
            state["qa"]["attempt"] = json!(history.len())
        }
    }
    row["status"] = json!(status);
    row["revision"] = json!(sha);
    row["result"] = json!(result);
    state["history"]
        .as_array_mut()
        .context("Invalid checkpoint")?
        .push(row);
    assignment::commit(&path, &state, movement)?;
    if let Some(g) = guard {
        g.commit()
    }
    crate::feedback::record_feedback_outcome(&state, verification_outcome);
    if (done || action == "back" || action == "verify") && crate::report::write(&state).is_err() {
        eprintln!("Checkpoint saved. Retry with pnpm workflow report {id}")
    }
    println!("{path} {status} {current} {guide}");
    if start || moved || matches!(current.as_str(), "findings" | "deliver") {
        match roadmap::hint(id) {
            Ok(h) => show_goal(&reg, h),
            Err(e) => eprintln!("{e}"),
        }
    }
    if done && let Err(e) = crate::worktree::cleanup(&state) {
        eprintln!("Task complete. Retry workflow cleanup {id} {e}")
    }
    if blocked {
        bail!("Verification failed")
    }
    if !done {
        next(id, &state, &reg)?
    }
    Ok(true)
}
