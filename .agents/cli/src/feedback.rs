use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, Metadata, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};
use tempfile::NamedTempFile;

const JOURNAL: &str = ".work/feedback.jsonl";
const EXPORT: &str = ".work/feedback-export.json";
const IMPORTS: &str = ".work/feedback-imports";
const REGISTRY: &str = ".work/feedback-projects.json";
const LOCK: &str = ".work/feedback-projects.lock";
const CONNECTION_USAGE: &str =
    "pnpm feedback connect PATH [--slot N] | list | disconnect N | collect";
const USAGE: &str = concat!(
    "pnpm feedback promote SCOPE skill|guide|reference \"Lesson\" --reviewed FILE#LNUMBER\n",
    "pnpm feedback report | review | export | import FILE --slot N\n",
    "pnpm feedback add TASK CATEGORY PATTERN \"Observation\" [--cause \"Cause\" --proposal \"Proposal\"]"
);
const SNAPSHOT_ERROR: &str =
    "Invalid feedback snapshot. Expected version 1 with aggregate counts only.";
const CATEGORIES: &[&str] = &[
    "correction",
    "friction",
    "failure",
    "missing_capability",
    "success",
    "suggestion",
];
const STAGES: &[&str] = &[
    "discovery",
    "diagnose",
    "requirements",
    "baseline",
    "design",
    "implement",
    "verify",
    "deliver",
    "collect",
    "compare",
    "findings",
    "other",
];

fn signal(key: &str) -> Option<(&'static str, &'static str)> {
    match key {
        "workflow.block" => Some((
            "friction",
            "Identify the missing input and test an earlier check.",
        )),
        "workflow.back" => Some((
            "friction",
            "Compare the return reasons and test the stage that missed the issue.",
        )),
        "workflow.reclassify" => Some((
            "friction",
            "Replay the initial request and check the route selection.",
        )),
        "verify.failed" => Some((
            "failure",
            "Reproduce the failing check and isolate the smallest regression case.",
        )),
        "verify.changed" => Some((
            "friction",
            "Check which files changed during verification and isolate generated output.",
        )),
        "workflow.resume" | "verify.passed" | "workflow.done" => Some(("success", "")),
        _ => None,
    }
}

fn failure_hint(key: &str) -> Option<&'static str> {
    match key {
        "verify.preflight" => Some(
            "Check the reported prerequisite. Run pnpm preflight for tools or inspect temporary space and missing fixtures for candidate failures.",
        ),
        "verify.isolation" => {
            Some("Review worktree setup, dependency installation or cleanup before retrying.")
        }
        _ => None,
    }
}

fn stat(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn single_link(stat: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        stat.nlink() == 1
    }
    #[cfg(not(unix))]
    {
        stat.is_file()
    }
}

fn private_file(stat: &Metadata) -> bool {
    stat.is_file() && single_link(stat)
}

fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .mode(0o600);
    }
    options
}

fn make_directory(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    Ok(builder.create(path)?)
}

fn directory(path: &Path, create: bool, message: &str) -> Result<bool> {
    if stat(path)?.is_none() && create {
        make_directory(path)?;
    }
    match stat(path)? {
        Some(stat) => {
            ensure!(stat.is_dir(), "{message}");
            Ok(true)
        }
        None => Ok(false),
    }
}

fn check_storage(root: &Path) -> Result<bool> {
    directory(
        &root.join(".work"),
        false,
        "Expected a local .work directory",
    )?;
    match stat(&root.join(JOURNAL))? {
        Some(stat) => {
            ensure!(
                private_file(&stat),
                "Expected a private regular feedback file"
            );
            Ok(true)
        }
        None => Ok(false),
    }
}

fn value_text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn task_id(value: &str) -> bool {
    static TASK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,62}$").unwrap());
    TASK.is_match(value)
}

fn stage_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn pattern_id(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9._-]{0,79}$").unwrap());
    PATTERN.is_match(value)
}

fn strip_space(value: &str) -> &str {
    value.trim_matches(|ch: char| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}')
}

fn valid_summary(value: &str) -> bool {
    static CONTROL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").unwrap());
    !strip_space(value).is_empty()
        && value.encode_utf16().count() <= 240
        && !CONTROL.is_match(value)
}

fn valid_date(text: &str) -> bool {
    DateTime::parse_from_rfc3339(text).is_ok()
        || DateTime::parse_from_rfc2822(text).is_ok()
        || NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
        || NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").is_ok()
}

fn valid_event(event: &Value) -> bool {
    let pattern = value_text(&event["pattern"]);
    if !task_id(value_text(&event["task"]))
        || !stage_id(value_text(&event["stage"]))
        || !pattern_id(pattern)
        || !valid_date(value_text(&event["at"]))
    {
        return false;
    }
    let category = value_text(&event["category"]);
    match event["source"].as_str() {
        Some("explicit") => {
            CATEGORIES.contains(&category)
                && valid_summary(value_text(&event["observation"]))
                && ((event.get("cause").is_none() && event.get("proposal").is_none())
                    || (valid_summary(value_text(&event["cause"]))
                        && valid_summary(value_text(&event["proposal"]))))
        }
        Some("workflow") => {
            signal(pattern).is_some_and(|(expected, _)| expected == category)
                && event
                    .get("target")
                    .is_none_or(|target| stage_id(value_text(target)))
        }
        _ => false,
    }
}

fn parse_events(content: &str, strict: bool) -> Result<Vec<Value>> {
    let mut rows = IndexMap::new();
    let mut skipped = 0;
    let mut synthetic = 0;
    for line in content.lines().filter(|line| !strip_space(line).is_empty()) {
        if let Ok(event) = serde_json::from_str::<Value>(line) {
            if event["source"] == "synthetic" {
                synthetic += 1;
                continue;
            }
            if valid_event(&event) {
                let key: Vec<_> = [
                    "source",
                    "task",
                    "at",
                    "step",
                    "stage",
                    "target",
                    "pattern",
                    "failure",
                    "category",
                    "observation",
                    "cause",
                    "proposal",
                ]
                .iter()
                .map(|field| &event[*field])
                .collect();
                rows.insert(serde_json::to_string(&key)?, event);
                continue;
            }
        }
        skipped += 1;
    }
    if strict {
        ensure!(skipped == 0, "Incomplete or invalid feedback journal");
    } else {
        if skipped != 0 {
            eprintln!("Skipped invalid feedback records: {skipped}");
        }
        if synthetic != 0 {
            println!("Synthetic observations excluded: {synthetic}");
        }
    }
    Ok(rows.into_values().collect())
}

fn read_events(root: &Path, strict: bool) -> Result<Vec<Value>> {
    if !check_storage(root)? {
        return Ok(Vec::new());
    }
    let mut file = private_options().read(true).open(root.join(JOURNAL))?;
    ensure!(
        private_file(&file.metadata()?),
        "Expected a private feedback file"
    );
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    parse_events(&String::from_utf8_lossy(&raw), strict)
}

fn append(root: &Path, record: &Value) -> Result<()> {
    check_storage(root)?;
    let mut file = private_options()
        .read(true)
        .append(true)
        .create(true)
        .open(root.join(JOURNAL))?;
    let metadata = file.metadata()?;
    ensure!(
        private_file(&metadata),
        "Expected a private regular feedback file"
    );
    let mut separator = *b"\n";
    if metadata.len() > 0 {
        file.seek(SeekFrom::Start(metadata.len() - 1))?;
        file.read_exact(&mut separator)?;
    }
    let separator = if separator[0] == b'\n' { "" } else { "\n" };
    let content = format!("{separator}{}\n", serde_json::to_string(record)?);
    file.write_all(content.as_bytes())?;
    Ok(())
}

fn harness_version(root: &Path) -> Result<String> {
    let marker = root.join(".agents/VERSION");
    let version = if stat(&marker)?.is_some_and(|stat| stat.is_file()) {
        strip_space(&fs::read_to_string(marker)?).to_owned()
    } else {
        let package: Value = serde_json::from_str(&fs::read_to_string(root.join("package.json"))?)?;
        value_text(&package["version"]).to_owned()
    };
    static VERSION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[0-9][a-zA-Z0-9.+-]{0,63}$").unwrap());
    ensure!(VERSION.is_match(&version), "Invalid harness version");
    Ok(version)
}

pub(crate) fn record_feedback(state: &Value) {
    record_feedback_outcome(state, None);
}

pub(crate) fn record_feedback_outcome(state: &Value, outcome: Option<&str>) {
    record_feedback_at(Path::new("."), state, outcome);
}

fn record_feedback_at(root: &Path, state: &Value, outcome: Option<&str>) {
    let Some(history) = state["history"].as_array() else {
        return;
    };
    let Some(event) = history.last() else {
        return;
    };
    let action = value_text(&event["action"]);
    let status = value_text(&event["status"]);
    let task = value_text(&state["change"]);
    let failure = match outcome {
        Some("preflight") => Some("verify.preflight"),
        Some("isolation") => Some("verify.isolation"),
        _ => None,
    };
    let pattern = if failure.is_some() {
        "verify.failed".to_owned()
    } else if let Some(outcome) = outcome {
        format!("verify.{outcome}")
    } else if action == "verify" {
        if status == "active" {
            "verify.passed".to_owned()
        } else {
            "verify.failed".to_owned()
        }
    } else if status == "done" {
        "workflow.done".to_owned()
    } else {
        format!("workflow.{action}")
    };
    let Some((category, _)) = signal(&pattern) else {
        return;
    };
    let result = (|| -> Result<()> {
        let mut record = json!({"task":task,"version":harness_version(root)?,"at":event["at"],
            "stage":event["stage"],"source":"workflow","category":category,"pattern":pattern});
        if let Some(failure) = failure {
            record["failure"] = json!(failure);
        }
        record["step"] = json!(history.len());
        if action == "back" {
            record["target"] = state["stage"].clone();
        }
        append(root, &record)
    })();
    if result.is_err() {
        eprintln!("Checkpoint saved. Could not append feedback to {JOURNAL}");
    }
    let lesson = |event: &Value| {
        matches!(
            value_text(&event["action"]),
            "block" | "back" | "reclassify"
        ) || (event["action"] == "verify" && event["status"] == "blocked")
    };
    if lesson(event) || (status == "done" && history.iter().any(lesson)) {
        println!(
            "If this revealed a reusable lesson, record the observation, known cause and proposed improvement."
        );
        println!(
            r#"  pnpm feedback add {task} CATEGORY PATTERN "Observation" --cause "Cause" --proposal "Proposal""#
        );
    }
}

fn add(root: &Path, args: &[String]) -> Result<()> {
    let [task, category, pattern, summary, options @ ..] = args else {
        bail!("{USAGE}");
    };
    ensure!(task_id(task), "Expected a task slug");
    ensure!(
        CATEGORIES.contains(&category.as_str()),
        "Categories: {}",
        CATEGORIES.join(", ")
    );
    ensure!(pattern_id(pattern), "Use a short lowercase pattern key");
    ensure!(
        valid_summary(summary),
        "Use a single line of up to 240 characters"
    );
    let details = match options {
        [] => None,
        [first, first_value, second, second_value]
            if (first == "--cause" && second == "--proposal")
                || (first == "--proposal" && second == "--cause") =>
        {
            ensure!(
                valid_summary(first_value) && valid_summary(second_value),
                "Use a single line of up to 240 characters for each cause and proposal"
            );
            if first == "--cause" {
                Some((first_value, second_value))
            } else {
                Some((second_value, first_value))
            }
        }
        _ => bail!("Supply --cause and --proposal together, once each"),
    };
    check_storage(root)?;
    let error = "Expected an existing, readable workflow task";
    let checkpoint = root.join(".work").join(format!("{task}.yaml"));
    ensure!(
        stat(&checkpoint)?.is_some_and(|stat| stat.is_file()),
        "{error}"
    );
    let state: Value = serde_saphyr::from_str(&fs::read_to_string(checkpoint).context(error)?)
        .map_err(|_| anyhow!("{error}"))?;
    ensure!(
        state["version"] == 1 && state["change"] == *task && state["history"].is_array(),
        "{error}"
    );
    let stage = value_text(&state["stage"]);
    ensure!(stage_id(stage), "Invalid task stage");

    let version = harness_version(root)?;
    let mut record = json!({"task":task,"version":version,"at":Utc::now().to_rfc3339_opts(SecondsFormat::Millis,true),
        "stage":stage,"source":"explicit","category":category,"pattern":pattern,"observation":strip_space(summary)});
    if let Some((cause, proposal)) = details {
        record["cause"] = json!(strip_space(cause));
        record["proposal"] = json!(strip_space(proposal));
    }
    append(root, &record)?;
    println!("Recorded {category} {pattern} for {task}");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn aggregates_discard_dimensions_outside_the_public_vocabulary() {
        let row = json!({"task":"private-task","at":"2026-12-20T01:02:03.000Z",
            "source":"explicit","category":"correction","pattern":"private.start",
            "stage":"privatestage","observation":"Unreleased notes"});
        let content = format!("{row}\n{row}\n");
        let events = parse_events(&content, true).unwrap();
        assert_eq!(events.len(), 1);
        let snapshot = build_snapshot(&events);
        assert_eq!(
            snapshot,
            json!({"version":1,"tasks":1,"groups":[
            {"signal":"note.correction","stage":"all","events":1,"tasks":1}]})
        );
        assert!(validate_snapshot(&snapshot).is_ok());
        assert!(!snapshot.to_string().contains("private"));
    }

    #[test]
    fn verification_hints_stay_local_and_changed_checks_keep_their_pattern() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join(".work")).unwrap();
        fs::write(root.join("package.json"), r#"{"version":"0.9.1"}"#).unwrap();
        let mut state = json!({"change":"sample","stage":"verify","history":[
            {"action":"verify","stage":"verify","status":"blocked","at":"2026-12-20T01:02:03.000Z"}
        ]});
        record_feedback_at(root, &state, Some("preflight"));
        let event = state["history"][0].clone();
        state["history"].as_array_mut().unwrap().push(event);
        record_feedback_at(root, &state, Some("changed"));
        let events = read_events(root, true).unwrap();
        assert_eq!(events[0]["pattern"], "verify.failed");
        assert_eq!(events[0]["failure"], "verify.preflight");
        assert_eq!(events[1]["pattern"], "verify.changed");
        assert!(
            !build_snapshot(&events)
                .to_string()
                .contains("verify.preflight")
        );
    }

    #[test]
    fn invalid_snapshot_does_not_replace_the_existing_slot() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let good = json!({"version":1,"tasks":0,"groups":[]});
        store_snapshot(root, &good, "1").unwrap();
        let slot = slot_file(root, "1").unwrap();
        let before = fs::read(&slot).unwrap();
        let bad = json!({"version":1,"tasks":0,"groups":[],"note":"private"});
        assert!(store_snapshot(root, &bad, "1").is_err());
        assert_eq!(fs::read(&slot).unwrap(), before);
    }
}

fn exact_fields(value: &Value, fields: &[&str]) -> bool {
    value.as_object().is_some_and(|object| {
        object.len() == fields.len() && fields.iter().all(|field| object.contains_key(*field))
    })
}

fn count(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| {
            let value = value.as_f64()?;
            ((0.0..=9_007_199_254_740_991.0).contains(&value) && value.fract() == 0.0)
                .then_some(value as u64)
        })
        .filter(|value| *value <= 9_007_199_254_740_991)
}

fn validate_snapshot(data: &Value) -> Result<()> {
    ensure!(
        exact_fields(data, &["version", "tasks", "groups"]) && count(&data["version"]) == Some(1),
        "{SNAPSHOT_ERROR}"
    );
    let tasks = count(&data["tasks"]).context(SNAPSHOT_ERROR)?;
    let groups = data["groups"].as_array().context(SNAPSHOT_ERROR)?;
    let mut seen = HashSet::new();
    let mut sum = 0_u128;
    for row in groups {
        ensure!(
            exact_fields(row, &["signal", "stage", "events", "tasks"]),
            "{SNAPSHOT_ERROR}"
        );
        let signal_key = value_text(&row["signal"]);
        let stage = value_text(&row["stage"]);
        ensure!(
            (signal(signal_key).is_some() && STAGES.contains(&stage))
                || (stage == "all"
                    && signal_key
                        .strip_prefix("note.")
                        .is_some_and(|name| CATEGORIES.contains(&name))),
            "{SNAPSHOT_ERROR}"
        );
        let events = count(&row["events"]).context(SNAPSHOT_ERROR)?;
        let row_tasks = count(&row["tasks"]).context(SNAPSHOT_ERROR)?;
        ensure!(
            events <= 1_000_000_000
                && row_tasks > 0
                && row_tasks <= events
                && row_tasks <= tasks
                && seen.insert((signal_key, stage)),
            "{SNAPSHOT_ERROR}"
        );
        sum += u128::from(row_tasks);
    }
    ensure!(u128::from(tasks) <= sum, "{SNAPSHOT_ERROR}");
    Ok(())
}

fn read_snapshot(path: &Path) -> Result<Value> {
    let raw = (|| -> Result<Vec<u8>> {
        ensure!(
            stat(path)?.is_some_and(|stat| stat.is_file()),
            "Expected a regular file"
        );
        let file = private_options().read(true).open(path)?;
        let metadata = file.metadata()?;
        const MAX_BYTES: u64 = 64 * 1024;
        ensure!(
            metadata.is_file() && metadata.len() <= MAX_BYTES,
            "Invalid file"
        );
        let mut raw = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut raw)?;
        ensure!(raw.len() <= MAX_BYTES as usize, "Invalid file");
        Ok(raw)
    })();
    let data = raw
        .and_then(|raw| Ok(serde_json::from_slice::<Value>(&raw)?))
        .map_err(|_| {
            anyhow!("Cannot read feedback snapshot. Expected a regular JSON file up to 64 KiB.")
        })?;
    validate_snapshot(&data)?;
    Ok(data)
}

fn save_private_json(path: &Path, data: &Value) -> Result<()> {
    ensure!(
        stat(path)?.is_none_or(|stat| private_file(&stat)),
        "Expected a private feedback file"
    );
    let parent = path.parent().context("Expected a feedback directory")?;
    let mut temp = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut temp, data)?;
    temp.write_all(b"\n")?;
    temp.persist(path)?;
    Ok(())
}

fn build_snapshot(records: &[Value]) -> Value {
    let mut groups = BTreeMap::<(String, &str), (usize, HashSet<&str>)>::new();
    let mut tasks = HashSet::new();
    for entry in records {
        let task = value_text(&entry["task"]);
        tasks.insert(task);
        let (key, stage) = if entry["source"] == "explicit" {
            (format!("note.{}", value_text(&entry["category"])), "all")
        } else {
            let stage = value_text(&entry["stage"]);
            (
                value_text(&entry["pattern"]).to_owned(),
                if STAGES.contains(&stage) {
                    stage
                } else {
                    "other"
                },
            )
        };
        let (count, tasks) = groups.entry((key, stage)).or_default();
        *count += 1;
        tasks.insert(task);
    }
    let groups: Vec<_> = groups.into_iter().map(|((signal, stage), (events, tasks))|
        json!({"signal":signal,"stage":stage,"events":events,"tasks":tasks.len()})
    ).collect();
    json!({"version":1,"tasks":tasks.len(),"groups":groups})
}

fn export(root: &Path) -> Result<()> {
    let events = read_events(root, false)?;
    let data = build_snapshot(&events);
    validate_snapshot(&data)?;
    directory(
        &root.join(".work"),
        true,
        "Expected a local feedback directory",
    )?;
    save_private_json(&root.join(EXPORT), &data)?;
    println!(
        "Exported {} {} to {EXPORT}",
        events.len(),
        plural(events.len() as u64, "event", "events")
    );
    Ok(())
}

fn valid_slot(slot: &str) -> bool {
    !slot.is_empty()
        && slot.len() <= 4
        && !slot.starts_with('0')
        && slot.bytes().all(|byte| byte.is_ascii_digit())
}

fn slot_file(root: &Path, slot: &str) -> Result<PathBuf> {
    ensure!(valid_slot(slot), "Expected --slot 1 to 9999");
    directory(
        &root.join(".work"),
        false,
        "Expected a local feedback directory",
    )?;
    directory(
        &root.join(IMPORTS),
        false,
        "Expected a local feedback directory",
    )?;
    Ok(root.join(IMPORTS).join(format!("{slot}.json")))
}

fn store_snapshot(root: &Path, data: &Value, slot: &str) -> Result<()> {
    let file = slot_file(root, slot)?;
    validate_snapshot(data)?;
    directory(
        &root.join(".work"),
        true,
        "Expected a local feedback directory",
    )?;
    directory(
        &root.join(IMPORTS),
        true,
        "Expected a local feedback directory",
    )?;
    save_private_json(&file, data)
}

fn import(root: &Path, source: &Path, slot: &str) -> Result<()> {
    let data = read_snapshot(source)?;
    store_snapshot(root, &data, slot)?;
    println!("Imported feedback into slot {slot}");
    Ok(())
}

fn plural(count: u64, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

fn counts(events: u64, tasks: u64) -> String {
    format!(
        "{events} {} · {tasks} {}",
        plural(events, "event", "events"),
        plural(tasks, "task", "tasks")
    )
}

fn key_order(key: &str) -> impl Iterator<Item = u32> + '_ {
    // Report and review keys contain only lowercase ASCII identifiers and fixed separators.
    key.chars().map(|character| match character {
        ' ' => 0,
        '_' => 1,
        '-' => 2,
        '.' => 3,
        '·' => 4,
        '→' => 5,
        character => character as u32,
    })
}

#[derive(Default)]
struct LocalGroup<'a> {
    tasks: IndexMap<&'a str, ()>,
    entries: Vec<&'a Value>,
}

fn show_local(root: &Path, review: bool) -> Result<()> {
    let records = read_events(root, false)?;
    if records.is_empty() {
        println!("No local workflow feedback yet.");
        return Ok(());
    }
    let mut groups = HashMap::<String, LocalGroup<'_>>::new();
    let mut all_tasks = HashSet::new();
    for entry in &records {
        let task = value_text(&entry["task"]);
        all_tasks.insert(task);
        let mut pattern = value_text(&entry["pattern"]);
        let path = if entry["source"] == "workflow" {
            let failure = value_text(&entry["failure"]);
            if pattern == "verify.failed" && failure_hint(failure).is_some() {
                pattern = failure;
            }
            let stage = value_text(&entry["stage"]);
            let target = value_text(&entry["target"]);
            if target.is_empty() {
                stage.to_owned()
            } else {
                format!("{stage} → {target}")
            }
        } else {
            "explicit".into()
        };
        let category = value_text(&entry["category"]);
        let group = groups
            .entry(format!("{category} · {pattern} · {path}"))
            .or_default();
        group.tasks.insert(task, ());
        group.entries.push(entry);
    }
    let label = if review {
        "Feedback review"
    } else {
        "Feedback report"
    };
    println!(
        "{label} · {}",
        counts(records.len() as u64, all_tasks.len() as u64)
    );
    let mut ranked: Vec<_> = groups.into_iter().collect();
    ranked.sort_by(|(a_key, a), (b_key, b)| {
        b.tasks
            .len()
            .cmp(&a.tasks.len())
            .then_with(|| b.entries.len().cmp(&a.entries.len()))
            .then_with(|| key_order(a_key).cmp(key_order(b_key)))
    });
    let mut candidates = 0;
    for (key, group) in ranked {
        let first = group.entries[0];
        let total = counts(group.entries.len() as u64, group.tasks.len() as u64);
        if !review {
            println!("{total} · {key}");
            continue;
        }
        if first["source"] == "workflow" && first["category"] == "success" {
            continue;
        }
        candidates += 1;
        let frequency = if group.tasks.len() > 1 {
            "Recurring"
        } else {
            "Single task"
        };
        println!("\n{frequency} · {key} · {total}");
        println!(
            "  Tasks: {}",
            group.tasks.keys().copied().collect::<Vec<_>>().join(", ")
        );
        if first["source"] == "workflow" {
            let advice = failure_hint(value_text(&first["failure"]))
                .or_else(|| signal(value_text(&first["pattern"])).map(|(_, advice)| advice))
                .unwrap_or_default();
            println!("  {advice}");
        } else {
            for entry in group.entries {
                println!(
                    "  {} · {} · {}",
                    value_text(&entry["task"]),
                    value_text(&entry["stage"]),
                    value_text(&entry["observation"])
                );
                if let Some(cause) = entry["cause"].as_str() {
                    println!("    Cause · {cause}");
                    println!("    Proposal · {}", value_text(&entry["proposal"]));
                }
            }
            println!(
                "  Reproduce a representative case and check a control before changing guidance."
            );
        }
    }
    if review && candidates == 0 {
        println!("No review candidates.");
    }
    Ok(())
}

#[derive(Default)]
struct ImportedGroup {
    events: u64,
    tasks: u64,
    slots: u64,
}

fn show_imported(root: &Path, review: bool) -> Result<()> {
    let imports = root.join(IMPORTS);
    if !directory(
        &root.join(".work"),
        false,
        "Expected a local feedback directory",
    )? || !directory(&imports, false, "Expected a local feedback directory")?
    {
        return Ok(());
    }
    let mut totals = HashMap::<(String, String), ImportedGroup>::new();
    let mut slots = Vec::new();
    let (mut events, mut tasks) = (0, 0);
    for file in fs::read_dir(imports)? {
        let file = file?;
        let Ok(name) = file.file_name().into_string() else {
            continue;
        };
        let Some(slot) = name.strip_suffix(".json").filter(|slot| valid_slot(slot)) else {
            continue;
        };
        let Ok(data) = read_snapshot(&file.path()) else {
            eprintln!("Skipped invalid feedback slot {slot}");
            continue;
        };
        slots.push(slot.parse::<u16>()?);
        tasks += count(&data["tasks"]).unwrap();
        for group in data["groups"].as_array().unwrap() {
            let key = value_text(&group["signal"]).to_owned();
            let stage = value_text(&group["stage"]).to_owned();
            let total = totals.entry((key, stage)).or_default();
            let row_events = count(&group["events"]).unwrap();
            total.slots += 1;
            total.tasks += count(&group["tasks"]).unwrap();
            total.events += row_events;
            events += row_events;
        }
    }
    if slots.is_empty() {
        return Ok(());
    }
    slots.sort_unstable();
    println!("\nImported feedback · {}", counts(events, tasks));
    println!(
        "Slots: {}",
        slots
            .into_iter()
            .map(|slot| slot.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut totals: Vec<_> = totals.into_iter().collect();
    totals.sort_by(|((a_signal, a_stage), a), ((b_signal, b_stage), b)| {
        b.slots
            .cmp(&a.slots)
            .then_with(|| b.tasks.cmp(&a.tasks))
            .then_with(|| b.events.cmp(&a.events))
            .then_with(|| key_order(a_signal).cmp(key_order(b_signal)))
            .then_with(|| key_order(a_stage).cmp(key_order(b_stage)))
    });
    let mut shown = 0;
    for ((key, stage), total) in totals {
        let advice = signal(&key)
            .map(|(_, advice)| advice)
            .filter(|advice| !advice.is_empty());
        if review && advice.is_none() && !key.starts_with("note.") {
            continue;
        }
        println!(
            "{} · {} {} · {key} · {stage}",
            counts(total.events, total.tasks),
            total.slots,
            plural(total.slots, "slot", "slots")
        );
        if review {
            println!(
                "  {}",
                advice.unwrap_or(
                    "Request a sanitized example before generalizing from category totals."
                )
            );
        }
        shown += 1;
    }
    if review && shown == 0 {
        println!("No imported review candidates.");
    }
    Ok(())
}

fn projects(root: &Path) -> Result<BTreeMap<u16, String>> {
    const ERROR: &str = "Check the private feedback project registry before continuing.";
    let path = root.join(REGISTRY);
    if stat(&path)?.is_none() {
        return Ok(BTreeMap::new());
    }
    (|| {
        let mut file = private_options().read(true).open(path)?;
        ensure!(private_file(&file.metadata()?), "{ERROR}");
        let mut text = Vec::new();
        file.read_to_end(&mut text)?;
        let value: Value = serde_json::from_slice(&text)?;
        let mut slots = BTreeMap::new();
        let mut roots = HashSet::new();
        for (slot, path) in value.as_object().context(ERROR)? {
            let path = path.as_str().context(ERROR)?;
            ensure!(
                valid_slot(slot) && Path::new(path).is_absolute() && roots.insert(path),
                "{ERROR}"
            );
            slots.insert(slot.parse()?, path.to_owned());
        }
        Ok(slots)
    })()
    .map_err(|_: anyhow::Error| anyhow!("{ERROR}"))
}

fn save_projects(root: &Path, slots: &BTreeMap<u16, String>) -> Result<()> {
    let slots: serde_json::Map<String, Value> = slots
        .iter()
        .map(|(slot, path)| (slot.to_string(), json!(path)))
        .collect();
    save_private_json(&root.join(REGISTRY), &Value::Object(slots))
}

fn connect(
    root: &Path,
    slots: &mut BTreeMap<u16, String>,
    path: &str,
    requested: Option<&str>,
) -> Result<()> {
    const ERROR: &str = "Expected another local project with a Broccoli version marker or a regular feedback journal.";
    let canonical = (|| -> Result<String> {
        let target = fs::canonicalize(root.join(path))?;
        ensure!(
            target != fs::canonicalize(root)? && stat(&target)?.is_some_and(|stat| stat.is_dir()),
            "{ERROR}"
        );
        directory(&target.join(".work"), false, ERROR)?;
        let permitted = match stat(&target.join(JOURNAL))? {
            Some(stat) => private_file(&stat),
            None => stat(&target.join(".agents/VERSION"))?.is_some_and(|stat| stat.is_file()),
        };
        ensure!(permitted, "{ERROR}");
        target
            .into_os_string()
            .into_string()
            .map_err(|_| anyhow!("{ERROR}"))
    })()
    .map_err(|_| anyhow!("{ERROR}"))?;
    if let Some((&slot, _)) = slots.iter().find(|(_, existing)| **existing == canonical) {
        ensure!(
            requested.is_none_or(|requested| requested == slot.to_string()),
            "Project already connected in slot {slot}"
        );
        println!("Already connected in slot {slot}");
        return Ok(());
    }
    let slot: u16 = if let Some(requested) = requested {
        slot_file(root, requested)?;
        requested.parse()?
    } else {
        let mut candidate = None;
        for slot in 1..=9999 {
            if !slots.contains_key(&slot) && stat(&slot_file(root, &slot.to_string())?)?.is_none() {
                candidate = Some(slot);
                break;
            }
        }
        candidate.context("No free feedback slot")?
    };
    let previous = stat(&slot_file(root, &slot.to_string())?)?;
    ensure!(!slots.contains_key(&slot), "Slot already connected");
    ensure!(
        previous.is_none_or(|stat| private_file(&stat)),
        "Unsafe feedback slot"
    );
    slots.insert(slot, canonical);
    save_projects(root, slots)?;
    println!("Connected slot {slot}");
    Ok(())
}

fn disconnect(root: &Path, slots: &mut BTreeMap<u16, String>, slot: &str) -> Result<()> {
    let snapshot = slot_file(root, slot)?;
    let number = slot.parse()?;
    ensure!(slots.contains_key(&number), "No connection in that slot");
    let pending = snapshot.with_extension("json.disconnect");
    let fresh = stat(&snapshot)?;
    if let Some(metadata) = &fresh {
        ensure!(
            private_file(metadata) && stat(&pending)?.is_none(),
            "Unsafe feedback slot"
        );
        fs::rename(&snapshot, &pending)?;
    }
    slots.remove(&number);
    if let Err(error) = save_projects(root, slots) {
        if fresh.is_some() {
            fs::rename(&pending, &snapshot)?;
        }
        return Err(error);
    }
    if fresh.is_some() {
        fs::remove_file(pending)?;
    }
    println!("Disconnected slot {slot}");
    Ok(())
}

fn collect(root: &Path, slots: &BTreeMap<u16, String>) -> Result<u8> {
    if slots.is_empty() {
        println!("No connected projects. Run pnpm feedback connect PATH.");
        return Ok(0);
    }
    let (mut updated, mut waiting, mut failed) = (0, 0, 0);
    let own = fs::canonicalize(root)?;
    for (&slot, path) in slots {
        let target = Path::new(path);
        let mut reason = "project unavailable or redirected";
        let result = (|| -> Result<()> {
            ensure!(
                fs::canonicalize(target)? == target
                    && target != own
                    && stat(target)?.is_some_and(|stat| stat.is_dir()),
                "{reason}"
            );
            reason = "unreadable or invalid journal";
            let records = read_events(target, true)?;
            if records.is_empty() {
                reason = "missing or empty journal";
                ensure!(
                    stat(&slot_file(root, &slot.to_string())?)?.is_none()
                        && stat(&target.join(".agents/VERSION"))?
                            .is_some_and(|stat| stat.is_file()),
                    "{reason}"
                );
                println!("Slot {slot} · waiting for the first event");
                waiting += 1;
                return Ok(());
            }
            reason = "could not save snapshot";
            store_snapshot(root, &build_snapshot(&records), &slot.to_string())?;
            println!("Slot {slot} · updated");
            updated += 1;
            Ok(())
        })();
        if result.is_err() {
            eprintln!("Slot {slot} · {reason} · previous counts unchanged");
            failed += 1;
        }
    }
    println!("Updated {updated} · waiting {waiting} · failed {failed}");
    show_imported(root, false)?;
    Ok(u8::from(failed != 0))
}

fn run_local_at(root: &Path, args: &[String]) -> Result<()> {
    match args {
        [command] if command == "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        [command, args @ ..] if command == "promote" => promote(root, args),
        [command, args @ ..] if command == "add" && args.len() >= 4 => add(root, args),
        [command] if command == "export" => export(root),
        [command, source, flag, slot] if command == "import" && flag == "--slot" => {
            import(root, &root.join(source), slot)
        }
        [command] if command == "report" || command == "review" => {
            let review = command == "review";
            show_local(root, review)?;
            show_imported(root, review)
        }
        _ => bail!("{USAGE}"),
    }
}

pub fn run_local(args: &[String]) -> Result<()> {
    run_local_at(Path::new("."), args)
}

fn run_at(root: &Path, args: &[String]) -> Result<u8> {
    let command = args.first().map(String::as_str).unwrap_or_default();
    if command.is_empty() || command == "--help" {
        println!("{CONNECTION_USAGE}\n{USAGE}");
        return Ok(0);
    }
    if !matches!(
        command,
        "connect" | "list" | "disconnect" | "collect" | "import"
    ) {
        run_local_at(root, args)?;
        return Ok(0);
    }
    directory(
        &root.join(".work"),
        false,
        "Expected a local .work directory",
    )?;
    if command == "list" {
        ensure!(args.len() == 1, "{CONNECTION_USAGE}");
        let slots = projects(root)?;
        for (slot, path) in &slots {
            println!("Slot {slot} · {}", serde_json::to_string(path)?);
        }
        if slots.is_empty() {
            println!("No connected projects. Run pnpm feedback connect PATH.");
        }
        return Ok(0);
    }
    directory(
        &root.join(".work"),
        true,
        "Expected a local .work directory",
    )?;
    let lock = root.join(LOCK);
    let mut file = private_options()
        .write(true)
        .create_new(true)
        .open(&lock)
        .map_err(|_| anyhow!("Feedback registry busy or unwritable. Check {LOCK}"))?;
    let result = (|| -> Result<u8> {
        write!(file, "{}", std::process::id())?;
        let mut slots = projects(root)?;
        match &args[1..] {
            [path] if command == "connect" => connect(root, &mut slots, path, None)?,
            [path, flag, slot] if command == "connect" && flag == "--slot" => {
                connect(root, &mut slots, path, Some(slot))?
            }
            [slot] if command == "disconnect" => disconnect(root, &mut slots, slot)?,
            [] if command == "collect" => return collect(root, &slots),
            args_tail if command == "import" => {
                let managed = args_tail
                    .get(2)
                    .filter(|slot| valid_slot(slot))
                    .and_then(|slot| slot.parse().ok())
                    .is_some_and(|slot| slots.contains_key(&slot));
                ensure!(!managed, "Slot managed by feedback collect");
                run_local_at(root, args)?;
            }
            _ => bail!("{CONNECTION_USAGE}"),
        }
        Ok(0)
    })();
    drop(file);
    fs::remove_file(lock)?;
    result
}

pub fn run(args: &[String]) -> Result<u8> {
    run_at(Path::new("."), args)
}

fn local_path(root: &Path, path: &str, directory: bool) -> Result<Option<PathBuf>> {
    if path.is_empty() || path.bytes().any(|byte| byte == b'\\' || byte < 32) {
        return Ok(None);
    }
    let mut file = root.to_path_buf();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if matches!(part, "" | "." | "..") {
            return Ok(None);
        }
        file.push(part);
        let Some(metadata) = stat(&file)? else {
            return Ok(None);
        };
        if directory || parts.peek().is_some() {
            if !metadata.is_dir() {
                return Ok(None);
            }
        } else if !private_file(&metadata) || metadata.len() > 256 * 1024 {
            return Ok(None);
        }
    }
    Ok(Some(file))
}

fn local_read(root: &Path, path: &str) -> Result<String> {
    local_path(root, path, false)?
        .map_or_else(|| Ok(String::new()), |path| Ok(fs::read_to_string(path)?))
}

fn feedback_origin(root: &Path) -> Result<Option<PathBuf>> {
    let root = fs::canonicalize(root)?;
    let Some(id) = root.file_name().and_then(|name| name.to_str()) else {
        return Ok(None);
    };
    let Some(ancestor) = root.ancestors().nth(3) else {
        return Ok(None);
    };
    if root != ancestor.join(".work/trees").join(id) {
        return Ok(None);
    }
    let error = "Cannot verify task worktree registration";
    let tree = format!(".work/trees/{id}");
    let contents = local_read(ancestor, &format!("{tree}/.git"))?;
    let pointer = contents.trim_end();
    let admin_name = pointer.rsplit('/').next().unwrap_or_default();
    ensure!(
        task_id(id)
            && !admin_name.is_empty()
            && admin_name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
        "{error}"
    );
    let admin = format!(".git/worktrees/{admin_name}");
    ensure!(
        pointer == format!("gitdir: {}", ancestor.join(&admin).display())
            && local_read(ancestor, &format!("{admin}/gitdir"))?.trim_end()
                == root.join(".git").to_string_lossy(),
        "{error}"
    );
    let yaml = local_read(ancestor, &format!(".work/{id}.yaml"))?;
    let mut budget = serde_saphyr::Budget::default();
    budget.max_aliases = 0;
    let options = serde_saphyr::options! { budget: Some(budget) };
    let state: Value =
        serde_saphyr::from_str_with_options(&yaml, options).map_err(|_| anyhow!("{error}"))?;
    let token = value_text(&state["worktree"]["token"]);
    let attempt = count(&state["worktree"]["attempt"])
        .filter(|attempt| *attempt > 0)
        .context(error)?;
    let branch = if attempt > 1 {
        format!("{id}-{attempt}")
    } else {
        id.into()
    };
    ensure!(
        state["change"] == id
            && !token.is_empty()
            && local_read(ancestor, &format!("{admin}/broccoli-task"))? == token
            && local_read(ancestor, &format!("{admin}/HEAD"))?.trim_end()
                == format!("ref: refs/heads/codex/{branch}"),
        "{error}"
    );
    Ok(Some(ancestor.to_path_buf()))
}

fn normalize(text: &str) -> String {
    static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}0-9]").unwrap());
    NON_WORD.replace_all(&text.to_lowercase(), "").into_owned()
}

fn check_journal(root: &Path, wording: &str) -> Result<()> {
    directory(&root.join(".work"), false, "Unsafe feedback directory")?;
    let journal = root.join(JOURNAL);
    if stat(&journal)?.is_some() {
        const LIMIT: u64 = 32 * 1024 * 1024;
        let file = private_options()
            .read(true)
            .open(journal)
            .context("Cannot check private feedback safely")?;
        let metadata = file.metadata()?;
        ensure!(
            private_file(&metadata) && metadata.len() <= LIMIT,
            "Cannot check private feedback safely"
        );
        let mut raw = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut raw)?;
        ensure!(
            raw.len() <= LIMIT as usize,
            "Cannot check private feedback safely"
        );
        let text = String::from_utf8_lossy(&raw);
        for row in text.lines().filter(|line| !strip_space(line).is_empty()) {
            let entry: Value =
                serde_json::from_str(row).map_err(|_| anyhow!("Invalid private feedback"))?;
            for key in ["observation", "proposal", "cause"] {
                if let Some(value) = entry[key].as_str() {
                    let raw = normalize(value);
                    ensure!(
                        !(raw.encode_utf16().count() >= 8 && wording.contains(&raw))
                            && !raw.contains(wording),
                        "Rewrite private feedback before review"
                    );
                }
            }
        }
    }
    Ok(())
}

fn promote(root: &Path, args: &[String]) -> Result<()> {
    const ERROR: &str = "Expected scoped, sanitized guidance and reviewed evidence";
    const PREFIX: &str = "- Reviewed lesson · ";
    const SKILL: &str = ".agents/skills/broccoli-verify/SKILL.md";
    const GUIDE: &str = "docs/operations.md";
    const REFERENCE: &str = "docs/architecture.md";
    const PROJECT: &str = ".broccoli/knowledge/project.md";
    let [scope, kind, lesson, reviewed, evidence] = args else {
        bail!("{ERROR}");
    };
    let destination = match kind.as_str() {
        "skill" => SKILL,
        "guide" => GUIDE,
        "reference" => REFERENCE,
        _ => bail!("{ERROR}"),
    };
    ensure!(reviewed == "--reviewed", "{ERROR}");
    let scopes = crate::plan::extension_scopes(root)?;
    let scopes: Vec<_> = scopes.iter().map(String::as_str).collect();
    ensure!(
        crate::plan::valid_guidance(scope, lesson, evidence, &scopes),
        "{ERROR}"
    );
    let digest =
        crate::plan::guidance_fingerprint(root, evidence)?.context("Missing local evidence")?;
    let wording = normalize(lesson);
    check_journal(root, &wording)?;
    if let Some(origin) = feedback_origin(root)? {
        check_journal(&origin, &wording)?;
    }

    let mut paths = vec![PROJECT, GUIDE, REFERENCE];
    let registry = local_read(root, ".agents/skill-sources.yaml")?;
    let skill_installed = if registry.is_empty() {
        true
    } else {
        let registry: Value =
            serde_saphyr::from_str(&registry).map_err(|_| anyhow!("Invalid skill-sources.yaml"))?;
        ensure!(
            registry["version"] == 1 && registry["skills"].is_object(),
            "Invalid skill-sources.yaml"
        );
        match registry.get("selection") {
            Some(selection) => selection
                .as_array()
                .context("Invalid skill-sources.yaml")?
                .iter()
                .any(|id| id == "broccoli-verify"),
            None => true,
        }
    };
    if skill_installed {
        paths.insert(1, SKILL);
    }
    for path in paths {
        let existing = local_read(root, path)?;
        for line in existing
            .lines()
            .filter_map(|line| line.strip_prefix(PREFIX))
        {
            let fields: Vec<_> = line.split(" · ").collect();
            let [existing_scope, existing_lesson, evidence, digest] = fields.as_slice() else {
                continue;
            };
            if *existing_scope == scope
                && normalize(existing_lesson) == wording
                && crate::plan::valid_guidance(existing_scope, existing_lesson, evidence, &[scope])
                && crate::plan::guidance_fingerprint(root, evidence)?.as_deref() == Some(*digest)
            {
                bail!("Already promoted");
            }
        }
    }

    let target = if kind == "skill"
        && (local_path(root, ".broccoli", true)?.is_some()
            || local_path(root, ".agents/managed.json", false)?.is_some())
    {
        PROJECT
    } else {
        destination
    };
    let file = local_path(root, target, false)?.context("Unsafe or missing destination")?;
    let mut file = private_options().append(true).open(file)?;
    let metadata = file.metadata()?;
    let record = format!("\n{PREFIX}{scope} · {lesson} · {evidence} · {digest}\n");
    ensure!(
        private_file(&metadata) && metadata.len() + record.len() as u64 <= 256 * 1024,
        "Unsafe or oversized destination"
    );
    file.write_all(record.as_bytes())?;
    println!("Review the diff in {target}");
    Ok(())
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn malformed_imports_never_disclose_input_or_replace_an_accepted_slot() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let source = root.join("received.json");
        let group = json!({"signal":"workflow.block","stage":"discovery","events":1,"tasks":1});
        let good = json!({"version":1,"tasks":1,"groups":[group]});
        fs::write(&source, good.to_string())?;
        import(root, &source, "1")?;
        let slot = slot_file(root, "1")?;
        let before = fs::read(&slot)?;
        let mut invalid = vec![
            "{\"private-field\":".into(),
            good.to_string() + &" ".repeat(65 * 1024),
        ];
        for (key, value) in [
            ("privateField", json!("private-value")),
            ("version", json!(2)),
            ("groups", json!([group, group])),
            ("tasks", json!(0)),
            ("tasks", json!(2)),
        ] {
            let mut data = good.clone();
            data[key] = value;
            invalid.push(data.to_string());
        }
        for (key, value) in [
            ("signal", json!("private-value")),
            ("stage", json!("private-value")),
            ("text", json!("private-value")),
            ("tasks", json!(2)),
            ("events", json!(1.5)),
        ] {
            let mut data = good.clone();
            data["groups"][0][key] = value;
            invalid.push(data.to_string());
        }
        let reject = |id: &str| -> Result<()> {
            let error = import(root, &source, id).unwrap_err();
            assert!(!format!("{error:#}").to_lowercase().contains("private-"));
            assert_eq!(fs::read(&slot)?, before);
            Ok(())
        };
        for payload in invalid {
            fs::write(&source, payload)?;
            reject("1")?;
        }
        fs::write(&source, good.to_string())?;
        for id in ["0", "10000", "../private-value"] {
            reject(id)?;
        }
        Ok(())
    }
}
