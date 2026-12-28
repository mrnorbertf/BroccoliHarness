mod executor;

use super::{V, cards, handoff, json, list};
use crate::{plan, revision, roadmap};
use anyhow::{Context, Result, ensure};
use chrono::{SecondsFormat, Utc};
use indexmap::IndexSet;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, env, fs, io, path::Path, process::Command};
use uuid::Uuid;

const CLIENT_LIMIT: usize = 8 * 1024 * 1024;
const PROBES: &[&str] = &[
    "Minimal change",
    "Alternative architecture",
    "Failure-first plan",
];

#[derive(Default)]
struct Options<'a> {
    goal: Option<&'a str>,
    strategy: Option<&'a str>,
    scope: Option<&'a str>,
    workflow: Option<&'a str>,
    files: Option<&'a str>,
    model: Option<&'a str>,
    budget: usize,
    feedback: Option<&'a str>,
    probes: usize,
    choose: bool,
    pick: Option<&'a str>,
}

fn number(text: &str) -> Option<usize> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    for (prefixes, radix) in [(["0x", "0X"], 16), (["0o", "0O"], 8), (["0b", "0B"], 2)] {
        for prefix in prefixes {
            if let Some(digits) = text.strip_prefix(prefix) {
                return usize::from_str_radix(digits, radix).ok();
            }
        }
    }
    text.parse::<f64>()
        .ok()
        .filter(|value| value.fract() == 0.0 && *value >= 0.0 && *value < 9_007_199_254_740_992.0)
        .map(|value| value as usize)
}

fn options<'a>(args: &'a [String], root: &Path) -> Result<Options<'a>> {
    let mut opts = HashMap::new();
    let mut goal = None;
    let mut choose = false;
    let mut literal = false;
    let mut items = args.iter().map(String::as_str);
    while let Some(item) = items.next() {
        if literal || item == "-" || !item.starts_with('-') {
            ensure!(goal.replace(item).is_none(), "Use a single quoted goal");
            continue;
        }
        if item == "--" {
            literal = true;
            continue;
        }
        if item == "--choose" {
            choose = true;
            continue;
        }
        let key = item
            .strip_prefix("--")
            .with_context(|| format!("Unknown option '{item}'"))?;
        let (key, value) = key
            .split_once('=')
            .map_or((key, None), |(key, value)| (key, Some(value)));
        ensure!(
            [
                "strategy", "scope", "workflow", "files", "budget", "feedback", "probes", "pick",
                "model"
            ]
            .contains(&key),
            "Unknown option '{item}'"
        );
        let value = value
            .or_else(|| {
                items
                    .next()
                    .filter(|value| !value.starts_with('-') || *value == "-")
            })
            .with_context(|| format!("Option '--{key}' argument missing"))?;
        opts.insert(key, value);
    }
    let get = |key| opts.get(key).copied();
    let budget = match get("budget") {
        Some(value) => number(value),
        None => Some(
            plan::local_preferences(&plan::Project(root))?["budget"]
                .as_u64()
                .unwrap_or(16) as usize,
        ),
    };
    let probes = get("probes").map_or(Some(0), number);
    let (Some(budget), Some(probes)) = (
        budget.filter(|n| (1..=64).contains(n)),
        probes.filter(|n| [0, 2, 3].contains(n)),
    ) else {
        anyhow::bail!("Invalid budget (1-64) or probes (0,2,3)");
    };
    ensure!(!choose || probes != 0, "--choose requires probes");
    Ok(Options {
        goal,
        choose,
        probes,
        budget,
        strategy: get("strategy"),
        scope: get("scope"),
        workflow: get("workflow"),
        files: get("files"),
        model: get("model"),
        feedback: get("feedback"),
        pick: get("pick"),
    })
}

fn select_strategy(policy: &V, preview: &V, requested: Option<&str>) -> Result<V> {
    let route = preview["route"].as_str().context("Missing planned route")?;
    let risk = preview["risk"].as_str().context("Missing planned risk")?;
    let preferred = preview["workflow"]
        .as_str()
        .map(|workflow| format!("{workflow}.{risk}"))
        .filter(|key| policy["weights"].get(key).is_some());
    let key = preferred.unwrap_or_else(|| format!("{route}.{risk}"));
    let weights = policy["weights"]
        .get(&key)
        .or_else(|| policy["weights"].get(risk))
        .and_then(V::as_object)
        .context("Invalid strategy policy")?;
    ensure!(
        policy["version"]
            .as_u64()
            .is_some_and(|version| (1..(1u64 << 53)).contains(&version)),
        "Invalid strategy policy"
    );
    ensure!(
        !weights.is_empty()
            && weights.iter().all(|(name, weight)| {
                ["solo", "double", "team"].contains(&name.as_str())
                    && weight.as_f64().is_some_and(|value| value >= 0.0)
            }),
        "Invalid strategy weights"
    );
    let strategy = if let Some(requested) = requested.filter(|mode| !matches!(*mode, "" | "auto")) {
        requested
    } else {
        let mut best = None;
        for (name, weight) in weights {
            let weight = weight.as_f64().unwrap_or(0.0);
            if weight > 0.0
                && !(route == "research" && name == "double")
                && best.is_none_or(|(_, highest)| weight > highest)
            {
                best = Some((name.as_str(), weight));
            }
        }
        best.map(|(name, _)| name)
            .context("No eligible workflow strategy")?
    };
    ensure!(
        ["solo", "double", "team"].contains(&strategy),
        "No eligible workflow strategy"
    );
    ensure!(
        strategy != "double" || route != "research",
        "Double needs a verification stage"
    );
    Ok(json!({"strategy":strategy,"key":key,"version":policy["version"],"weights":weights}))
}

type Expected<'a> = Option<(&'a V, &'a str)>;

fn cli_command(root: &Path, args: &[String], expected: Expected<'_>) -> Result<String> {
    let mut command = Command::new(env::current_exe()?);
    command.current_dir(root).arg("workflow").args(args);
    if let Some((state, revision)) = expected {
        command.env(
            "BROCCOLI_EXPECT",
            json!([list(&state["history"]).len(), revision]).to_string(),
        );
    }
    if args.first().is_some_and(|name| name == "verify") {
        ensure!(command.status()?.success(), "Workflow failed");
        return Ok(String::new());
    }
    let result = command.output()?;
    ensure!(
        result.stdout.len() <= CLIENT_LIMIT && result.stderr.len() <= CLIENT_LIMIT,
        "Workflow output exceeds 8 MiB"
    );
    if !result.status.success() {
        let reason = if !result.stderr.is_empty() {
            &result.stderr
        } else {
            &result.stdout
        };
        let reason = String::from_utf8_lossy(reason);
        anyhow::bail!(
            "{}",
            if reason.is_empty() {
                "Workflow failed"
            } else {
                reason.trim_end()
            }
        );
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

fn checkpoint(root: &Path, id: &str) -> Result<V> {
    Ok(roadmap::load_task(root, id)?.1)
}

fn current(root: &Path, id: &str) -> Result<V> {
    let state = checkpoint(root, id)?;
    let work = if state["status"] == "done" {
        root.to_path_buf()
    } else {
        revision::task_dir_at(root, &state, true)?
    };
    let revision = if state["status"] == "done" {
        state["revision"]
            .as_str()
            .context("Missing revision")?
            .to_owned()
    } else {
        revision::revision(&work)?
    };
    let registry = cards::registry(&plan::Project(&work), false)?;
    handoff::payload(&state, &["--context".into()], &work, &revision, &registry)
}

fn start(
    root: &Path,
    id: &str,
    options: &Options<'_>,
    dir: &Path,
    command: &mut impl FnMut(&Path, &[String], Expected<'_>) -> Result<String>,
) -> Result<()> {
    let goal = options.goal.context("Expected a goal")?;
    let mut args = vec![format!("--id={id}")];
    for (name, value) in [
        ("files", options.files),
        ("scope", options.scope),
        ("workflow", options.workflow),
    ] {
        if let Some(value) = value {
            args.push(format!("--{name}={value}"));
        }
    }
    args.extend(["--".into(), goal.into()]);
    let preview = plan::preview(&args, root)?;
    ensure!(
        list(&preview["blockers"]).is_empty(),
        "{}",
        list(&preview["blockers"])
            .iter()
            .filter_map(V::as_str)
            .collect::<Vec<_>>()
            .join(". ")
    );
    let policy = plan::resolve_extensions(&plan::Project(root))?.strategies;
    let mut selection = select_strategy(&policy, &preview, options.strategy)?;
    let mut roles: IndexSet<_> = list(&preview["roles"])
        .iter()
        .filter_map(V::as_str)
        .collect();
    if selection["strategy"] == "double" {
        roles.insert("reviewer");
    }
    let mode = if selection["strategy"] == "team" {
        "team"
    } else {
        "solo"
    };
    let mut args = [
        "start", id, "adaptive", goal, "--mode", mode, "--source", "agent", "--reason",
    ]
    .map(str::to_owned)
    .to_vec();
    args.push(format!("Stage policy {selection}"));
    if !roles.is_empty() {
        args.extend([
            "--roles".into(),
            roles.into_iter().collect::<Vec<_>>().join(","),
        ]);
    }
    for (name, value) in [
        ("files", options.files),
        ("scope", options.scope),
        ("model", options.model),
        ("workflow", options.workflow),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            args.extend([format!("--{name}"), value.into()]);
        }
    }
    let info = command(root, &args, None)?;
    selection["id"] = json!(id);
    selection["goal"] = json!(goal);
    selection["probes"] = json!(options.probes);
    if options.choose {
        selection["choose"] = json!(true);
    }
    selection["gates"] = preview["gates"].clone();
    if let Some(workflow) = preview.get("workflow") {
        selection["workflow"] = workflow.clone();
    }
    selection["route"] = preview["route"].clone();
    selection["started"] = json!(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true));
    cards::save(dir, "task.json", &selection)?;
    println!("{}", info.trim());
    Ok(())
}

fn attempt(state: &V) -> i64 {
    list(&state["history"])
        .iter()
        .rposition(|event| !matches!(event["action"].as_str(), Some("work" | "finish" | "cancel")))
        .map_or(-1, |index| index as i64)
}

fn active_assignment(state: &V) -> bool {
    let mut crew = HashMap::new();
    for entry in list(&state["history"])
        .iter()
        .skip((attempt(state) + 1) as usize)
    {
        crew.insert(entry["agent"].as_str(), &entry["action"]);
    }
    crew.values().any(|action| **action == "work")
}

fn ensure_checkpoint(
    root: &Path,
    id: &str,
    count: usize,
    stage: &str,
    expected_attempt: i64,
) -> Result<V> {
    let now = checkpoint(root, id)?;
    ensure!(
        list(&now["history"]).len() == count
            && now["status"] == "active"
            && now["stage"] == stage
            && attempt(&now) == expected_attempt,
        "Concurrent checkpoint change"
    );
    Ok(now)
}

fn result_paths(values: &[V]) -> Vec<V> {
    values
        .iter()
        .filter_map(|value| value.get("path").cloned())
        .collect()
}

fn trunc(text: &str, size: usize) -> String {
    String::from_utf16_lossy(&text.encode_utf16().take(size).collect::<Vec<_>>())
}

fn joined_json(value: &V) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn sandbox(write: bool) -> &'static str {
    if write {
        "workspace-write"
    } else {
        "read-only"
    }
}

fn present(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn runtime(
    root: &Path,
    args: &[String],
    mut command: impl FnMut(&Path, &[String], Expected<'_>) -> Result<String>,
    mut invoke: impl FnMut(&Path, &V, bool, Option<&str>) -> Result<V>,
) -> Result<()> {
    let id = args
        .get(1)
        .filter(|id| cards::slug(id))
        .context("Expected a task slug")?;
    ensure!(
        env::var_os("BROCCOLI_STAGE_WORKER").is_none_or(|value| value.is_empty()),
        "Workers cannot dispatch workflows"
    );
    let mut options = options(&args[2..], root)?;
    let runner = cards::Runner::acquire(root, id)?;
    let dir = &runner.dir;
    let task_path = dir.join("task.json");
    if options.goal.is_some_and(|goal| !goal.is_empty()) {
        ensure!(!present(&task_path)?, "Resume with run ID only");
        start(root, id, &options, dir, &mut command)?;
    } else {
        ensure!(
            [
                options.workflow,
                options.strategy,
                options.scope,
                options.files,
                options.model
            ]
            .into_iter()
            .all(|value| value.is_none_or(str::is_empty))
                && options.probes == 0,
            "Strategy, scope, files, model and probes are set at start"
        );
    }
    let initial = checkpoint(root, id)?;
    let task = cards::read_record(&task_path)?.unwrap_or_else(
        || json!({"id":id,"goal":initial["goal"],"strategy":initial["mode"],"probes":0}),
    );
    ensure!(task["goal"] == initial["goal"], "Task goal changed");
    let mut budget = options.budget;
    loop {
        let state = checkpoint(root, id)?;
        if state["status"] == "done" {
            cards::reflect(&state, dir)?;
            println!("Delivered {id} .work/cards/{id} .work/reports/{id}/report.md");
            return Ok(());
        }
        if state["status"] == "blocked"
            && list(&state["history"])
                .last()
                .is_some_and(|event| event["action"] == "block")
            && let Some(feedback) = options.feedback.filter(|text| !text.trim().is_empty())
        {
            let live = current(root, id)?;
            let revision = live["revision"].as_str().context("Missing revision")?;
            command(
                root,
                &["resume".into(), id.clone(), feedback.into()],
                Some((&state, revision)),
            )?;
            options.feedback = None;
            continue;
        }
        ensure!(
            state["status"] == "active",
            "Resolve blocker and use workflow resume first"
        );
        let work = revision::task_dir_at(root, &state, true)?;
        let handoff = current(root, id)?;
        let ext = plan::resolve_extensions(&plan::Project(root))?;
        let stages = cards::workflow_stages(root, &state, &ext)?;
        let records = cards::accepted(&state, dir, &stages)?;
        let corrections = cards::corrections(&state)?;
        let stage = state["stage"].as_str().context("Missing stage")?;
        let index = attempt(&state);
        let step = format!("attempt-{index}");
        let pending = format!("{step}.pending");
        let pending_path = dir.join(&pending);
        let jobs = cards::jobs(root, &work, &state, &ext)?;
        ensure!(
            !state["worktree"].is_null() || state["route"] == "research",
            "Dispatch requires a task worktree"
        );
        ensure!(
            !present(&pending_path)?,
            "Uncertain dispatch. Inspect worker and worktree before recovery: .work/cards/{id}/{pending}"
        );
        ensure!(!active_assignment(&state), "An assignment is still active");
        let selection_file = format!("{step}.alternatives.json");
        let selection_path = dir.join(&selection_file);
        let model = handoff["planningModel"]
            .as_str()
            .or_else(|| state["adaptive"]["inputs"]["model"].as_str());
        let expected = handoff["revision"].as_str().context("Missing revision")?;
        let probes = task["probes"].as_u64().unwrap_or(0) as usize;
        ensure!(
            [0, 2, 3].contains(&probes),
            "Invalid budget (1-64) or probes (0,2,3)"
        );
        if probes > 0 && matches!(stage, "requirements" | "design") && !present(&selection_path)? {
            ensure!(budget >= probes, "Insufficient probe budget");
            let owner = ext
                .owners
                .get(stage)
                .cloned()
                .or_else(|| {
                    plan::base_route(&plan::Project(root), state["route"].as_str()?, false)
                        .ok()?
                        .get(stage)
                        .cloned()
                })
                .context("Missing stage owner")?;
            let mut results = Vec::new();
            for probe in &PROBES[..probes] {
                let mut packet =
                    cards::build(&work, &state, &handoff, &records, &owner, Some(probe))?;
                packet["corrections"] = json!(corrections);
                let result = invoke(&work, &packet, false, model)?;
                ensure!(
                    result["status"] == "ready" && current(root, id)?["revision"] == expected,
                    "Incomplete or stale alternative"
                );
                results.push(result);
                budget -= 1;
            }
            cards::save(
                dir,
                &selection_file,
                &json!({"revision":expected,"results":results}),
            )?;
        }
        let mut alternatives = None;
        if let Some(mut choices) = cards::read_record(&selection_path)? {
            ensure!(choices["revision"] == expected, "Stale alternatives");
            let results = choices["results"]
                .as_array()
                .context("Missing alternative results")?;
            let summaries: Vec<_> = results
                .iter()
                .map(|result| result["summary"].clone())
                .collect();
            if task["choose"] == true && options.pick.is_none_or(str::is_empty) {
                println!(
                    "Select with --pick 1..{} {}",
                    summaries.len(),
                    serde_json::to_string_pretty(&summaries)?
                );
                return Ok(());
            }
            alternatives = Some(
                if let Some(pick) = options.pick.take().filter(|pick| !pick.is_empty()) {
                    let index = number(pick)
                        .and_then(|number| number.checked_sub(1))
                        .filter(|index| *index < summaries.len())
                        .context("Invalid selection")?;
                    choices["chosen"] = json!(index + 1);
                    cards::save(dir, &selection_file, &choices)?;
                    vec![summaries[index].clone()]
                } else {
                    summaries
                },
            );
        }
        let mut count = list(&state["history"]).len();
        let mut results = Vec::new();
        for (role, assigned, write) in jobs {
            let key = format!("{step}.{role}.json");
            let prior = cards::read_record(&dir.join(&key))?;
            if let Some(record) = prior.as_ref().filter(|record| record["status"] == "ready") {
                ensure!(
                    current(root, id)?["revision"] == record["revision"],
                    "Saved result no longer matches candidate"
                );
                results.push(record.clone());
                continue;
            }
            ensure!(
                prior.is_none() || options.feedback.is_some_and(|text| !text.trim().is_empty()),
                "Provide --feedback after a demo or blocker"
            );
            ensure!(budget > 0, "Session budget reached. Continue with run {id}");
            budget -= 1;
            let mut packet = cards::build(&work, &state, &handoff, &records, &role, None)?;
            packet["corrections"] = json!(corrections);
            packet["sandbox"] = json!(sandbox(write));
            if let Some(alternatives) = &alternatives {
                packet["alternatives"] = json!(alternatives);
                packet["instructions"]
                    .as_array_mut()
                    .context("Missing worker instructions")?
                    .push(json!(
                        "Use the chosen proposal or compose the alternatives. Explain the decision."
                    ));
            }
            if let Some(feedback) = options
                .feedback
                .take()
                .filter(|feedback| !feedback.is_empty())
            {
                let mut value = json!({"feedback":feedback});
                if let Some(previous) = prior.as_ref().and_then(|result| result.get("summary")) {
                    value["previous"] = previous.clone();
                }
                packet["correction"] = value;
            }
            let agent = if state["mode"] == "solo" && role != "reviewer" {
                "lead".into()
            } else {
                format!("worker-{}", Uuid::new_v4())
            };
            let intent = json!({"stage":stage,"role":role,"agent":agent,"write":write,"attempt":packet["attempt"],"revision":expected,"input":joined_json(&packet)?});
            if assigned {
                let checkpoint = ensure_checkpoint(root, id, count, stage, index)?;
                command(
                    root,
                    &[
                        "work".into(),
                        id.clone(),
                        agent.clone(),
                        role.clone(),
                        format!("Execute {stage}"),
                    ],
                    Some((&checkpoint, expected)),
                )?;
                count += 1;
            }
            ensure_checkpoint(root, id, count, stage, index)?;
            cards::save(dir, &pending, &intent)?;
            println!("{stage} {role} {}", sandbox(write));
            let result = invoke(&work, &packet, write, model)?;
            let live = current(root, id)?;
            let revision = live["revision"].as_str().context("Missing revision")?;
            ensure!(
                live["stage"] == stage
                    && live["attempt"] == index
                    && live["status"] == "active"
                    && (write || revision == expected),
                "Stale dispatch"
            );
            let status = result["status"]
                .as_str()
                .filter(|status| ["ready", "blocked", "demo"].contains(status))
                .context("Missing stage result status")?;
            let summary = result["summary"]
                .as_str()
                .context("Missing stage result summary")?;
            ensure!(
                status != "ready" || !list(&result["evidence"]).is_empty(),
                "Empty stage evidence"
            );
            let frozen: Vec<_> = list(&packet["documents"])
                .iter()
                .filter(|doc| {
                    stage == "implement"
                        || (stage == "design"
                            && doc["path"]
                                .as_str()
                                .is_some_and(|path| path.ends_with("/proposal.md")))
                })
                .cloned()
                .collect();
            ensure!(
                cards::snapshot(&work, &result_paths(&frozen))? == frozen,
                "Approved requirements changed. Return to the owning stage"
            );
            let paths = result["artifacts"]
                .as_array()
                .context("Missing stage artifact list")?;
            let artifacts = cards::snapshot(&work, paths)?;
            let mut record = intent;
            for (key, value) in result.as_object().context("Missing stage result")? {
                record[key] = value.clone();
            }
            record["artifacts"] = json!(artifacts);
            record["revision"] = json!(revision);
            cards::save(dir, &key, &record)?;
            if assigned {
                let checkpoint = ensure_checkpoint(root, id, count, stage, index)?;
                let action = if status == "ready" {
                    "finish"
                } else {
                    "cancel"
                };
                command(
                    root,
                    &[action.into(), id.clone(), agent, summary.into()],
                    Some((&checkpoint, revision)),
                )?;
                count += 1;
            }
            let checkpoint = ensure_checkpoint(root, id, count, stage, index)?;
            fs::remove_file(&pending_path)?;
            if status != "ready" {
                command(
                    root,
                    &["block".into(), id.clone(), format!("{status} {summary}")],
                    Some((&checkpoint, revision)),
                )?;
                println!(
                    "{status} {summary} {}",
                    serde_json::to_string_pretty(&artifacts)?
                );
                return Ok(());
            }
            results.push(record);
        }
        let live = ensure_checkpoint(root, id, count, stage, index)?;
        let last = results.last().context("Missing stage results")?;
        let revision = last["revision"]
            .as_str()
            .context("Missing result revision")?;
        let summary = results
            .iter()
            .filter_map(|result| result["summary"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let evidence: Vec<_> = results
            .iter()
            .flat_map(|result| list(&result["evidence"]))
            .collect();
        let artifacts: Vec<_> = results
            .iter()
            .flat_map(|result| list(&result["artifacts"]))
            .collect();
        let action = if stage == "verify" { "verify" } else { "pass" };
        let note = evidence
            .iter()
            .filter_map(|value| value.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let record = json!({"id":Uuid::new_v4().to_string(),"stage":stage,"summary":summary,"evidence":evidence,"artifacts":artifacts,"revision":revision});
        cards::save(
            dir,
            &format!("{}.json", list(&live["history"]).len()),
            &record,
        )?;
        let mut transition = vec![
            action.into(),
            id.clone(),
            format!(
                "[card:{}] {} {}",
                joined_json(&record)?,
                trunc(&summary, 1800),
                trunc(&note, 1600)
            ),
        ];
        if list(&state["scope"]).iter().any(|tag| tag == "ui")
            && matches!(stage, "design" | "verify" | "findings")
        {
            let decisions = list(&last["evidence"])
                .iter()
                .filter_map(V::as_str)
                .find_map(|item| item.strip_prefix("DESIGN:"))
                .map(str::trim)
                .unwrap_or_default();
            transition.extend(["--ds".into(), decisions.into()]);
        }
        command(root, &transition, Some((&live, revision)))?;
    }
}

pub(super) fn run(args: &[String]) -> Result<()> {
    runtime(&env::current_dir()?, args, cli_command, executor::execute)
}

#[cfg(test)]
mod stage_runtime {
    use super::*;

    #[test]
    fn keep_independent_review() -> Result<()> {
        let policy: V = serde_json::from_str(include_str!("../../../strategies.json"))?;
        let medium_risk = json!({"route":"feature", "risk":"medium"});
        assert_eq!(
            select_strategy(&policy, &medium_risk, None)?["strategy"],
            "double"
        );
        let low_risk = json!({"route":"feature", "risk":"low"});
        assert!(select_strategy(&policy, &low_risk, Some("plain")).is_err());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strategy_matches_project_weights_and_rejects_double_for_research() -> Result<()> {
        let policy = json!({"version":1,"weights":{"medium":{"double":2,"solo":1},"custom.medium":{"team":3,"solo":2}}});
        assert_eq!(
            select_strategy(
                &policy,
                &json!({"route":"feature","risk":"medium","workflow":"custom"}),
                None
            )?["strategy"],
            "team"
        );
        assert_eq!(
            select_strategy(&policy, &json!({"route":"research","risk":"medium"}), None)?["strategy"],
            "solo"
        );
        assert!(
            select_strategy(
                &policy,
                &json!({"route":"research","risk":"medium"}),
                Some("double")
            )
            .is_err()
        );
        Ok(())
    }

    fn generated_research_fixture(dir: &Path) -> Result<V> {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for path in [
            ".agents/workflows/research.yaml",
            ".agents/stages/discovery/CONTEXT.md",
            ".agents/stages/collect/CONTEXT.md",
            ".agents/stages/compare/CONTEXT.md",
            ".agents/stages/findings/CONTEXT.md",
            ".codex/agents/lead.toml",
            ".codex/agents/analyst.toml",
            ".codex/agents/architect.toml",
        ] {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().context("Missing fixture parent")?)?;
            fs::copy(sources.join(path), file)?;
        }
        let state = json!({"version":1,"change":"fixture","route":"research","goal":"Fixture",
            "revision":revision::revision(dir)?,"stage":"discovery","status":"active","mode":"solo",
            "history":[{"action":"start","result":"Fixture"}]});
        fs::create_dir_all(dir.join(".work"))?;
        fs::write(dir.join(".work/fixture.yaml"), serde_json::to_vec(&state)?)?;
        Ok(state)
    }

    #[test]
    fn pending_dispatch_prevents_retry_before_executor_is_called() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        generated_research_fixture(dir)?;
        let runner = cards::Runner::acquire(dir, "fixture")?;
        cards::save(
            &runner.dir,
            "attempt-0.pending",
            &json!({"stage":"discovery"}),
        )?;
        drop(runner);
        let args = ["run".into(), "fixture".into()];
        let error = runtime(
            dir,
            &args,
            |_, _, _| panic!("no transitions"),
            |_, _, _, _| panic!("no workers"),
        )
        .expect_err("pending dispatch");
        assert!(error.to_string().starts_with("Uncertain dispatch."));
        assert!(dir.join(".work/cards/fixture/attempt-0.pending").exists());
        assert!(!dir.join(".work/cards/fixture/runner").exists());
        Ok(())
    }
    #[test]
    fn mocked_worker_transitions_once_and_retains_stage_dependencies() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path();
        let initial = generated_research_fixture(root)?;
        let args = [
            "run".into(),
            "fixture".into(),
            "--budget".into(),
            "1".into(),
        ];
        let mut transitions = 0;
        let mut workers = 0;
        let err = runtime(root, &args, |root, args, expected| {
            transitions += 1;
            assert_eq!(args[0], "pass");
            let (authoritative, revision) = expected.context("Missing checkpoint expectation")?;
            assert_eq!(authoritative, &initial);
            let mut accepted = authoritative.clone();
            accepted["revision"] = json!(revision);
            accepted["stage"] = json!("collect");
            accepted["history"].as_array_mut().context("Missing fixture history")?.push(json!({
                "action":"pass","stage":"discovery","status":"active","revision":revision,"result":args[2],
            }));
            fs::write(root.join(".work/fixture.yaml"), serde_json::to_vec(&accepted)?)?;
            Ok(String::new())
        }, |root, packet, write, _| {
            workers += 1;
            assert_eq!(packet["sandbox"], "read-only");
            assert_eq!(packet["stage"], "discovery");
            assert!(!write);
            assert!(root.join(".work/cards/fixture/attempt-0.pending").exists());
            Ok(json!({"status":"ready","summary":"Scope reviewed","evidence":["Observed criteria"],"artifacts":[]}))
        }).expect_err("budget exhausted before second dispatch");
        assert!(
            err.to_string().contains("Session budget reached"),
            "{err:#}"
        );
        assert_eq!((transitions, workers), (1, 1));
        assert!(!root.join(".work/cards/fixture/attempt-0.pending").exists());
        let state = checkpoint(root, "fixture")?;
        assert_eq!(state["stage"], "collect");
        let records = cards::accepted(
            &state,
            &root.join(".work/cards/fixture"),
            &["discovery".into(), "collect".into()],
        )?;
        assert_eq!(records[0]["evidence"], json!(["Observed criteria"]));
        Ok(())
    }
    #[test]
    fn read_only_worker_with_changed_files_cannot_commit_and_leaves_pending_marker() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path();
        let original = generated_research_fixture(root)?;
        let args = ["run".into(), "fixture".into()];
        let error = runtime(root, &args, |_, _, _| panic!("stale result must not advance"), |root, _, write, _| {
            assert!(!write);
            fs::write(root.join("changed.md"), "simulated unexpected change")?;
            Ok(json!({"status":"ready","summary":"Ready","evidence":["Evidence"],"artifacts":["changed.md"]}))
        }).expect_err("read-only result changed the candidate");
        assert_eq!(error.to_string(), "Stale dispatch");
        assert_eq!(checkpoint(root, "fixture")?, original);
        let cards = root.join(".work/cards/fixture");
        assert!(cards.join("attempt-0.pending").is_file());
        assert!(!cards.join("attempt-0.lead.json").exists());
        assert!(!cards.join("runner").exists());
        Ok(())
    }
}
