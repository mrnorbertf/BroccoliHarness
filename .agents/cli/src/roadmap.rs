use anyhow::{Context, Result, anyhow, ensure};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::LazyLock,
};

const FILE: &str = "ROADMAP.md";
const LEGACY_FILE: &str = ".work/legacy-acceptance.json";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Now,
    Next,
    Later,
    Ideas,
    Done,
}

impl Section {
    const ALL: [Self; 5] = [Self::Now, Self::Next, Self::Later, Self::Ideas, Self::Done];
    const ORDER: &str = "Now, Next, Later, Ideas, Done";

    fn name(self) -> &'static str {
        match self {
            Self::Now => "Now",
            Self::Next => "Next",
            Self::Later => "Later",
            Self::Ideas => "Ideas",
            Self::Done => "Done",
        }
    }
}

struct Item<'a> {
    index: usize,
    section: Section,
    title: &'a str,
    after: Vec<&'a str>,
    waiting: Option<Vec<&'a str>>,
    issue: Option<String>,
    legacy: bool,
}

type Items<'a> = IndexMap<&'a str, Item<'a>>;

fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n').map(|line| {
        line.strip_suffix('\n')
            .map_or(line, |line| line.strip_suffix('\r').unwrap_or(line))
    })
}

fn slug(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 63
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn js_space(character: char) -> bool {
    (character.is_whitespace() && character != '\u{85}') || character == '\u{feff}'
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::String(value) => !value.is_empty(),
        Value::Number(value) => value.as_f64().is_some_and(|n| n != 0.0),
        _ => true,
    }
}

fn show_value(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::String(value)) => value.to_owned(),
        Some(value) => value.to_string(),
    }
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn optional_stat(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

fn read_regular(path: &Path, error: &str) -> Result<String> {
    ensure!(
        optional_stat(path)?.is_some_and(|stat| stat.is_file()),
        "{error}"
    );
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

fn task_file(root: &Path, id: &str) -> PathBuf {
    root.join(".work").join(format!("{id}.yaml"))
}

fn occupied(root: &Path, id: &str) -> bool {
    task_file(root, id).exists()
}

pub(crate) fn load_task(root: &Path, id: &str) -> Result<(String, Value)> {
    ensure!(slug(id), "Invalid task ID");
    let path = task_file(root, id);
    let text = read_regular(&path, "Expected a regular file")?;
    let value: Value = serde_saphyr::from_str(&text).map_err(|_| anyhow!("Invalid checkpoint"))?;
    ensure!(
        value["version"] == 1 && value["change"] == id && value["history"].is_array(),
        "Invalid checkpoint"
    );
    Ok((text, value))
}

pub(crate) fn task_ids(root: &Path) -> Result<Vec<String>> {
    let directory = root.join(".work");
    if !optional_stat(&directory)?.is_some_and(|stat| stat.is_dir()) {
        return Ok(Vec::new());
    }
    let mut ids = Vec::new();
    for entry in fs::read_dir(directory)? {
        if let Ok(name) = entry?.file_name().into_string()
            && let Some(id) = name.strip_suffix(".yaml").filter(|id| slug(id))
        {
            ids.push(id.to_owned());
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

fn passed(step: &Value) -> bool {
    matches!(step["status"].as_str(), Some("passed" | "reused"))
}

pub fn acceptance_issue(state: &Value) -> Option<String> {
    acceptance_error(state, &state["revision"], true)
}

fn acceptance_error(state: &Value, revision: &Value, delivered: bool) -> Option<String> {
    if !truthy(revision)
        || (delivered && (state["status"] != "done" || state["revision"] != *revision))
    {
        return Some("Workflow has not delivered this revision".into());
    }

    let history = array(&state["history"]);
    let Some(index) = history
        .iter()
        .rposition(|event| event["action"] == "verify")
    else {
        return Some("Missing or stale verification".into());
    };
    let verified = &history[index];
    if verified["stage"] != "verify" || verified["revision"] != *revision {
        return Some("Missing or stale verification".into());
    }
    let tail = &history[index + 1..];
    if tail.iter().any(|event| {
        matches!(
            event["action"].as_str(),
            Some("back" | "resume" | "block" | "replan" | "reclassify")
        )
    }) {
        return Some("Verification was superseded".into());
    }
    if delivered
        && !tail.iter().any(|event| {
            event["action"] == "pass"
                && event["stage"] == "deliver"
                && event["revision"] == *revision
                && event["status"] == "done"
        })
    {
        return Some("Missing delivery".into());
    }

    for run in std::iter::once(verified)
        .chain(tail.iter().filter(|event| event["action"] == "integration"))
    {
        let application = &run["application"];
        if truthy(application)
            && (application["status"] != "passed"
                || application["recovery"]["failed"].as_f64() != Some(0.0))
        {
            return Some("Missing application acceptance or failed recovery".into());
        }
        let checks = &run["verification"];
        let steps = array(&checks["steps"]);
        if run["revision"] != *revision
            || run["status"] != "active"
            || !matches!(checks["level"].as_str(), Some("focused" | "full"))
            || !steps
                .iter()
                .any(|step| truthy(&step["name"]) && step["name"] != "Preflight")
            || !steps.iter().all(passed)
        {
            return Some(format!(
                "Failed, incomplete or stale {}",
                show_value(run.get("action"))
            ));
        }
        let scenarios = array(&run["scenarios"]);
        if !scenarios.iter().all(passed)
            || array(&state["scenarios"]).iter().any(|name| {
                !scenarios
                    .iter()
                    .any(|row| row["name"] == *name && truthy(&row["test"]))
            })
        {
            return Some("Missing passing scenario evidence".into());
        }
    }

    if array(&state["scope"]).iter().any(|scope| scope == "ui")
        && (!truthy(&verified["ds"]) || array(&verified["screenshots"]).len() < 2)
    {
        return Some("Missing visual review".into());
    }
    None
}

fn legacy_inventory(root: &Path) -> Result<Vec<Value>> {
    let path = root.join(LEGACY_FILE);
    if optional_stat(&path)?.is_none() {
        return Ok(Vec::new());
    }
    let text = read_regular(&path, &format!("Expected regular file: {}", path.display()))?;
    let mut data: Value = serde_json::from_str(&text)?;
    ensure!(data["version"] == 1, "Invalid legacy snapshot");
    Ok(std::mem::take(
        data["entries"]
            .as_array_mut()
            .context("Invalid legacy snapshot")?,
    ))
}

fn roadmap_file(root: &Path) -> Result<&'static str> {
    let directory = root.join(".broccoli");
    ensure!(
        optional_stat(&directory)?.is_none_or(|stat| stat.is_dir()),
        "Unsafe installation directory"
    );
    let config = directory.join("install.json");
    if optional_stat(&config)?.is_none() {
        return Ok(FILE);
    }
    let text = read_regular(
        &config,
        &format!("Expected regular file: {}", config.display()),
    )?;
    let data: Value = serde_json::from_str(&text)?;
    match data["roadmap"].as_str() {
        Some(FILE) => Ok(FILE),
        Some(".broccoli/ROADMAP.md") => Ok(".broccoli/ROADMAP.md"),
        _ => Err(anyhow!("Invalid roadmap path")),
    }
}

fn roadmap_source(root: &Path) -> Result<String> {
    let path = roadmap_file(root)?;
    read_regular(&root.join(path), &format!("{path} must be a regular file"))
}

fn legacy_rows(root: &Path) -> Result<HashMap<String, String>> {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- `([a-z][a-z0-9-]*)` ").unwrap());
    let path = root.join(roadmap_file(root)?);
    let mut rows = HashMap::new();
    if optional_stat(&path)?.is_some() {
        let text = read_regular(&path, &format!("Expected regular file: {}", path.display()))?;
        let mut section = "";
        for line in split_lines(&text) {
            if line.starts_with("## ") {
                section = line;
            }
            if let Some(row) = ID.captures(line) {
                rows.insert(row[1].to_owned(), digest(&format!("{section}\n{line}")));
            }
        }
    }
    Ok(rows)
}

fn legacy_reason(
    root: &Path,
    inventory: &[Value],
    id: &str,
    state: &Value,
    raw: &str,
) -> Result<Option<String>> {
    let Some(entry) = inventory
        .iter()
        .find(|entry| entry["id"] == id && entry["status"] == state["status"])
    else {
        return Ok(None);
    };
    let plan = legacy_rows(root)?;
    let row_matches = match plan.get(id) {
        Some(row) => entry["row"] == *row,
        None => entry.get("row").is_none(),
    };
    Ok(
        (row_matches && entry["checkpoint"] == digest(raw) && truthy(&entry["reason"]))
            .then(|| show_value(entry.get("reason"))),
    )
}

fn parse_items(text: &str) -> Result<Items<'_>> {
    static ENTRY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^- `([^`]+)` ([^\r\n\u{2028}\u{2029}]+)$").unwrap());
    let mut items = Items::new();
    let mut sections = Section::ALL.into_iter();
    let mut section = None;
    for (index, line) in split_lines(text).enumerate() {
        let line_number = index + 1;
        if let Some(name) = line.strip_prefix("## ") {
            section = sections.next();
            ensure!(
                section.is_some_and(|expected| expected.name() == name),
                "{FILE}:{line_number} — expected order {}",
                Section::ORDER
            );
            continue;
        }
        let Some(section) = section else {
            continue;
        };
        if line.trim_matches(js_space).is_empty() {
            continue;
        }
        let row = ENTRY
            .captures(line)
            .filter(|row| slug(&row[1]))
            .ok_or_else(|| anyhow!("{FILE}:{line_number} — expected entry “- `id` Outcome”"))?;
        let id = row.get(1).unwrap().as_str();
        let body = row.get(2).unwrap().as_str();
        ensure!(
            !items.contains_key(id),
            "{FILE}:{line_number} — duplicate {id}"
        );

        // Older roadmaps use the Russian spelling of the dependency marker.
        let legacy_prefix = body.strip_prefix("(\u{043f}\u{043e}\u{0441}\u{043b}\u{0435}");
        let dependency = body
            .strip_prefix("(after ")
            .or_else(|| legacy_prefix.and_then(|suffix| suffix.strip_prefix(' ')));
        let prefix = dependency.and_then(|after| {
            let (dependencies, title) = after.split_once(')')?;
            (!dependencies.is_empty()).then_some((dependencies, title.strip_prefix(' ')?))
        });
        ensure!(
            prefix.is_some()
                || !(body.trim_start_matches(js_space).starts_with("(after")
                    || legacy_prefix.is_some()),
            "{FILE}:{line_number} — invalid dependencies"
        );
        let (after, title) = match prefix {
            Some((dependencies, title)) => {
                let mut split = dependencies.split(',');
                let mut ids = vec![split.next().unwrap()];
                ids.extend(split.map(|value| value.trim_start_matches(js_space)));
                (ids, title)
            }
            None => (Vec::new(), body),
        };
        ensure!(
            !title.trim_matches(js_space).is_empty()
                && after.iter().all(|id| slug(id))
                && after.iter().collect::<HashSet<_>>().len() == after.len(),
            "{FILE}:{line_number} — check the outcome and dependencies"
        );
        items.insert(
            id,
            Item {
                index,
                section,
                title,
                after,
                waiting: None,
                issue: None,
                legacy: false,
            },
        );
    }
    ensure!(
        section == Some(Section::Done),
        "{FILE} — required sections {}",
        Section::ORDER
    );
    Ok(items)
}

fn check_dependencies(items: &mut Items<'_>) -> Result<()> {
    // Resolve prerequisites before their dependents while preserving input order
    // for diagnostics. Keep the traversal on the heap for long roadmaps.
    let ids: Vec<_> = items.keys().copied().collect();
    let mut visiting = HashSet::new();
    for id in ids {
        if items[id].waiting.is_some() {
            continue;
        }
        let mut stack = vec![(id, 0)];
        visiting.insert(id);
        while let Some((current, offset)) = stack.last_mut() {
            let id = *current;
            if let Some(dependency) = items[id].after.get(*offset).copied() {
                *offset += 1;
                let prerequisite = items
                    .get(dependency)
                    .ok_or_else(|| anyhow!("{FILE} — missing dependency {dependency}"))?;
                if prerequisite.waiting.is_none() {
                    ensure!(
                        visiting.insert(dependency),
                        "{FILE} — dependency cycle at {dependency}"
                    );
                    stack.push((dependency, 0));
                }
            } else {
                let waiting = items[id]
                    .after
                    .iter()
                    .copied()
                    .filter(|dependency| {
                        let item = &items[dependency];
                        item.section != Section::Done
                            || item
                                .waiting
                                .as_ref()
                                .is_some_and(|waiting| !waiting.is_empty())
                    })
                    .collect();
                items.get_mut(id).unwrap().waiting = Some(waiting);
                visiting.remove(id);
                stack.pop();
            }
        }
    }
    Ok(())
}

fn read_items<'a>(
    root: &Path,
    text: &'a str,
    strict: bool,
    repair: Option<&str>,
) -> Result<Items<'a>> {
    let mut items = parse_items(text)?;
    let lines: Vec<_> = split_lines(text).collect();
    let inventory = legacy_inventory(root)?;
    let historical: HashSet<_> = inventory
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .collect();
    for (&id, item) in &mut items {
        if item.section != Section::Done || repair == Some(id) {
            continue;
        }
        if !occupied(root, id) {
            if historical.contains(id) {
                ensure!(!strict, "{FILE} — missing historical checkpoint for {id}");
                item.issue = Some("Missing historical checkpoint".into());
                item.section = Section::Now;
            }
            continue;
        }
        let (raw, state) = load_task(root, id)?;
        let issue = acceptance_issue(&state).or_else(|| {
            (truthy(&state["acceptedRow"]) && state["acceptedRow"] != digest(lines[item.index]))
                .then(|| "Accepted roadmap text changed".into())
        });
        if let Some(issue) = issue {
            item.legacy = legacy_reason(root, &inventory, id, &state, &raw)?.is_some();
            ensure!(
                !strict || item.legacy,
                "{FILE} — {id} acceptance invalid: {issue}"
            );
            item.issue = Some(issue);
            item.section = Section::Now;
        }
    }
    if strict {
        for id in task_ids(root)? {
            if items
                .get(id.as_str())
                .is_some_and(|item| item.section == Section::Done || item.legacy)
            {
                continue;
            }
            let (_, state) = load_task(root, &id)?;
            ensure!(
                !truthy(&state["acceptedRow"]) || state["status"] != "done",
                "{FILE} — missing accepted Done row for {id}"
            );
        }
    }
    check_dependencies(&mut items)?;
    Ok(items)
}

fn current_legacy_entry(
    root: &Path,
    entry: &Value,
    plan: &HashMap<String, String>,
) -> Result<bool> {
    let Some(id) = entry["id"].as_str().filter(|id| slug(id)) else {
        return Ok(false);
    };
    let row_matches = match plan.get(id) {
        Some(row) => entry["row"] == *row,
        None => entry.get("row").is_none(),
    };
    let path = task_file(root, id);
    if !row_matches || !optional_stat(&path)?.is_some_and(|stat| stat.is_file()) {
        return Ok(false);
    }
    let raw = read_regular(&path, &format!("Expected regular file: {}", path.display()))?;
    Ok(entry["checkpoint"] == digest(&raw))
}

pub fn legacy_issue(state: &Value) -> Result<Option<String>> {
    let root = Path::new(".");
    let inventory = legacy_inventory(root)?;
    if let Some(entry) = inventory
        .iter()
        .find(|entry| entry["id"] == state["change"] && entry["status"] == state["status"])
        && current_legacy_entry(root, entry, &legacy_rows(root)?)?
        && truthy(&entry["reason"])
    {
        return Ok(Some(show_value(entry.get("reason"))));
    }
    Ok(None)
}

pub fn debt() -> Result<Value> {
    debt_at(Path::new("."))
}

fn debt_at(root: &Path) -> Result<Value> {
    let plan = legacy_rows(root)?;
    let mut debt = Vec::new();
    for entry in legacy_inventory(root)? {
        if current_legacy_entry(root, &entry, &plan)? {
            let record = ["id", "status", "reason"]
                .into_iter()
                .filter_map(|key| entry.get(key).map(|value| (key.to_owned(), value.clone())))
                .collect();
            debt.push(Value::Object(record));
        }
    }
    Ok(Value::Array(debt))
}

pub fn migrate() -> Result<()> {
    capture_legacy_at(Path::new("."))?;
    println!("{}", serde_json::to_string_pretty(&debt()?)?);
    Ok(())
}

fn capture_legacy_at(root: &Path) -> Result<()> {
    let snapshot = root.join(LEGACY_FILE);
    ensure!(
        optional_stat(&snapshot)?.is_none(),
        "Legacy history already captured"
    );
    let payload = legacy_bytes(root)?;
    fs::create_dir_all(root.join(".work"))?;
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(snapshot)?;
    file.write_all(&payload)?;
    Ok(())
}

pub(crate) fn legacy_bytes(root: &Path) -> Result<Vec<u8>> {
    let directory = root.join(".work");
    let mut entries = Vec::new();
    if let Some(stat) = optional_stat(&directory)? {
        ensure!(stat.is_dir(), "Unsafe workflow directory");
        for entry in fs::read_dir(&directory)? {
            ensure!(
                !entry?.file_name().to_string_lossy().ends_with(".writer"),
                "Busy workflow writer"
            );
        }
        let plan = legacy_rows(root)?;
        for id in task_ids(root)? {
            let (raw, state) =
                load_task(root, &id).with_context(|| format!("Invalid checkpoint: {id}"))?;
            if truthy(&state["acceptanceVersion"])
                || (state["route"] == "research"
                    && state["status"] == "done"
                    && !plan.contains_key(&id))
            {
                continue;
            }
            let reason = match state["status"].as_str() {
                Some("done") => acceptance_issue(&state),
                Some("blocked") => Some("Blocked before upgrade".into()),
                _ => Some("In progress before upgrade".into()),
            };
            if let Some(reason) = reason {
                let mut entry = serde_json::Map::new();
                entry.insert("id".into(), serde_json::json!(id));
                if let Some(status) = state.get("status") {
                    entry.insert("status".into(), status.clone());
                }
                entry.insert("reason".into(), serde_json::json!(reason));
                entry.insert("checkpoint".into(), serde_json::json!(digest(&raw)));
                if let Some(row) = plan.get(&id) {
                    entry.insert("row".into(), serde_json::json!(row));
                }
                entries.push(Value::Object(entry));
            }
        }
    }
    let payload = serde_json::json!({"version":1,"entries":entries});
    Ok(format!("{}\n", serde_json::to_string_pretty(&payload)?).into_bytes())
}

pub fn completion_issue(state: &Value) -> Result<Option<String>> {
    completion_issue_at(Path::new("."), state)
}

pub(crate) fn completion_issue_at(root: &Path, state: &Value) -> Result<Option<String>> {
    if state["route"] == "research" {
        return Ok(None);
    }
    let issue = acceptance_issue(state);
    if issue.is_some() || !truthy(&state["roadmap"]) {
        return Ok(issue);
    }
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;
    let item = state["change"].as_str().and_then(|id| items.get(id));
    if item.is_some_and(|item| item.section == Section::Done) {
        Ok(None)
    } else {
        Ok(Some(
            item.and_then(|item| item.issue.clone())
                .unwrap_or_else(|| "Missing accepted Done row".into()),
        ))
    }
}

fn available_in_head(root: &Path, state: &Value) -> bool {
    let verified = array(&state["history"])
        .iter()
        .rfind(|event| event["action"] == "verify");
    let revision = state["revision"].as_str().unwrap_or_default();
    if state["status"] != "done"
        || !verified
            .is_some_and(|event| event["status"] == "active" && event["revision"] == revision)
        || !matches!(revision.len(), 40 | 64)
        || !revision
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return false;
    }
    Command::new("git")
        .args(["merge-base", "--is-ancestor", revision, "HEAD"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn integration_blockers<'a>(
    root: &Path,
    item: &Item<'a>,
    items: &Items<'a>,
    cache: &mut HashMap<&'a str, bool>,
) -> Result<Vec<&'a str>> {
    if item
        .waiting
        .as_ref()
        .is_some_and(|waiting| !waiting.is_empty())
    {
        return Ok(Vec::new());
    }
    let mut visited = HashSet::new();
    let mut blocked = Vec::new();
    let mut pending: Vec<_> = item.after.iter().rev().copied().collect();
    while let Some(id) = pending.pop() {
        if !visited.insert(id) {
            continue;
        }
        let available = match cache.entry(id) {
            std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let available = if occupied(root, id) {
                    let (_, state) = load_task(root, id)?;
                    acceptance_issue(&state).is_none()
                        && (!truthy(&state["worktree"]) || available_in_head(root, &state))
                } else {
                    true
                };
                *entry.insert(available)
            }
        };
        if !available {
            blocked.push(id);
        }
        pending.extend(items[id].after.iter().rev().copied());
    }
    Ok(blocked)
}

#[cfg(harness_checkout)]
pub(crate) fn workspace_items(root: &Path) -> Result<(String, Value)> {
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;
    let mut rows = serde_json::Map::new();
    let mut cache = HashMap::new();
    for (&id, item) in &items {
        let mut waiting = item.waiting.clone().unwrap_or_default();
        if matches!(item.section, Section::Next | Section::Now) {
            waiting.extend(integration_blockers(root, item, &items, &mut cache)?);
        }
        let mut row = serde_json::json!({
            "id": id,
            "index": item.index,
            "section": item.section.name(),
            "title": item.title,
            "after": item.after,
            "waiting": waiting,
        });
        if let Some(issue) = &item.issue {
            row["issue"] = serde_json::json!(issue);
        }
        if item.legacy {
            row["legacy"] = Value::Bool(true);
        }
        rows.insert(id.to_owned(), row);
    }
    Ok((text, Value::Object(rows)))
}

#[cfg(harness_checkout)]
pub(crate) fn workspace_replace(
    root: &Path,
    id: &str,
    expected: &str,
    next: &str,
) -> Result<String> {
    let file = roadmap_file(root)?;
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;
    let item = items
        .get(id)
        .filter(|item| item.section == Section::Now && item.title == expected)
        .context("The roadmap changed. Reconcile the approved criterion.")?;
    let next = next.trim();
    ensure!(
        !next.is_empty()
            && !next.starts_with("(after ")
            && !next.starts_with("(\u{043f}\u{043e}\u{0441}\u{043b}\u{0435} "),
        "Keep dependencies separate from criteria."
    );
    let mut lines: Vec<String> = split_lines(&text).map(str::to_owned).collect();
    if text.ends_with('\n') {
        lines.push(String::new());
    }
    let prefix = lines[item.index]
        .strip_suffix(expected)
        .context("Unexpected roadmap entry")?;
    static BREAKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]+").unwrap());
    let title = BREAKS.replace_all(next, " ").into_owned();
    lines[item.index] = format!("{prefix}{title}");
    let output = lines.join(if text.contains("\r\n") { "\r\n" } else { "\n" });
    save_at(
        root,
        Movement {
            file,
            expected: text,
            output,
        },
    )?;
    Ok(title)
}

fn next<'a>(
    root: &Path,
    items: &'a Items<'a>,
    cache: &mut HashMap<&'a str, bool>,
) -> Result<Option<(&'a str, &'a Item<'a>)>> {
    for (&id, item) in items {
        if item.section == Section::Next
            && item.waiting.as_ref().is_none_or(Vec::is_empty)
            && !occupied(root, id)
            && integration_blockers(root, item, items, cache)?.is_empty()
        {
            return Ok(Some((id, item)));
        }
    }
    Ok(None)
}

fn run_at(root: &Path, command: &str) -> Result<String> {
    if command == "check" {
        return Ok(format!(
            "{} ✓ {}\n",
            roadmap_file(root)?,
            checked_count(root)?
        ));
    }
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;

    let mut out = String::new();
    let mut cache = HashMap::new();
    if command == "status" {
        for (&id, item) in &items {
            let _ = write!(out, "{} {id} — {}", item.section.name(), item.title);
            if let Some(waiting) = item.waiting.as_ref().filter(|waiting| !waiting.is_empty()) {
                let _ = write!(out, " · waiting for {}", waiting.join(", "));
            }
            if matches!(item.section, Section::Next | Section::Now) {
                let blocked = integration_blockers(root, item, &items, &mut cache)?;
                if !blocked.is_empty() {
                    let _ = write!(out, " · awaiting integration of {}", blocked.join(", "));
                }
                if occupied(root, id) {
                    if item.section == Section::Next {
                        out.push_str(" · ID taken, check workflow status");
                    } else {
                        let (_, state) = load_task(root, id)?;
                        if let Some(issue) = &item.issue {
                            let _ = write!(out, " · acceptance invalid — {issue}");
                        } else {
                            let _ = write!(
                                out,
                                " · {} / {}",
                                show_value(state.get("stage")),
                                show_value(state.get("status"))
                            );
                        }
                    }
                }
            }
            out.push('\n');
        }
    }
    if let Some((id, item)) = next(root, &items, &mut cache)? {
        let _ = writeln!(out, "Next up · {id} — {}", item.title);
    } else {
        out.push_str("No available goals in Next\n");
    }
    Ok(out)
}

pub fn run(args: &[String]) -> Result<()> {
    let command = args.first().map(String::as_str).unwrap_or("status");
    ensure!(
        args.len() <= 1 && matches!(command, "status" | "check" | "next"),
        "pnpm roadmap [status|check|next]"
    );
    print!("{}", run_at(Path::new("."), command)?);
    Ok(())
}

pub(crate) fn checked_count(root: &Path) -> Result<usize> {
    let text = roadmap_source(root)?;
    Ok(read_items(root, &text, true, None)?.len())
}

pub fn hint(id: &str) -> Result<String> {
    let root = Path::new(".");
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;
    let file = roadmap_file(root)?;
    Ok(items.get(id).map_or_else(
        || format!("Check the goal against {file}"),
        |item| format!("{} · {}", item.section.name(), item.title),
    ))
}

pub(crate) struct Movement {
    file: &'static str,
    expected: String,
    output: String,
}

pub(crate) fn delivery_issue(state: &Value, revision: &str) -> Option<String> {
    acceptance_error(state, &Value::String(revision.into()), false)
}

pub(crate) fn current_digest() -> Result<String> {
    Ok(digest(&roadmap_source(Path::new("."))?))
}
impl Movement {
    pub(crate) fn batch_move(&self, key: &Value) -> Value {
        serde_json::json!({"key":key,"before":digest(&self.expected),"after":digest(&self.output)})
    }
}
pub(crate) fn verification_digest(state: &Value) -> Result<String> {
    let root = Path::new(".");
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, None)?;
    digest_roadmap(state, &text, &items)
}

fn digest_roadmap(state: &Value, text: &str, items: &Items<'_>) -> Result<String> {
    if !truthy(&state["worktree"]) && array(&state["batchIds"]).is_empty() {
        return Ok(digest(text));
    }
    let mut pending = vec![state["change"].as_str().unwrap_or_default()];
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(item) = items.get(id) {
            rows.push(serde_json::json!([
                id,
                item.section.name(),
                item.title,
                item.after
            ]));
            pending.extend(item.after.iter().rev().copied());
        }
    }
    Ok(digest(&serde_json::to_string(&rows)?))
}

fn full_check_label(root: &Path) -> Result<&'static str> {
    if root.join(".broccoli/adoption.json").exists() {
        return Ok("native checks");
    }
    let path = root.join("package.json");
    if path.exists() {
        let package: Value = serde_json::from_slice(&fs::read(path)?)?;
        if package["packageManager"]
            .as_str()
            .is_some_and(|manager| manager.starts_with("npm@"))
        {
            return Ok("npm run check:ci");
        }
    }
    Ok("pnpm check:ci")
}

pub(crate) fn transition(state: &mut Value, action: &str, stage: &str) -> Result<Option<Movement>> {
    transition_at(Path::new("."), state, action, stage)
}

fn transition_at(
    root: &Path,
    state: &mut Value,
    action: &str,
    stage: &str,
) -> Result<Option<Movement>> {
    if !matches!(action, "start" | "pass" | "back") {
        return Ok(None);
    }
    let id = state["change"]
        .as_str()
        .context("Invalid task ID")?
        .to_owned();
    ensure!(slug(&id), "Invalid task ID");
    let file = roadmap_file(root)?;
    let text = roadmap_source(root)?;
    let items = read_items(root, &text, false, (action == "back").then_some(&id))?;
    let item = items.get(id.as_str());
    if state["route"] == "research" && !(truthy(&state["legacyResearch"]) && action == "back") {
        ensure!(
            item.is_none() || action != "start",
            "{file} — reserve this ID for implementation and pick a separate research ID"
        );
        return Ok(None);
    }
    ensure!(
        item.is_some() || !truthy(&state["roadmap"]),
        "{file} — missing entry {id}"
    );
    let Some(item) = item else {
        return Ok(None);
    };
    ensure!(
        item.issue.is_none(),
        "{file} — repair {id} with workflow back before continuing"
    );
    state["roadmap"] = Value::Bool(true);

    let deliver = action == "pass" && stage == "deliver";
    let reopen = action == "back" && item.section == Section::Done;
    ensure!(
        reopen || matches!(item.section, Section::Now | Section::Next),
        "{file} — get approval to move {id} from {} to Next",
        item.section.name()
    );
    if action == "start" || deliver || item.section == Section::Next {
        let waiting = item.waiting.as_deref().unwrap_or_default();
        ensure!(
            waiting.is_empty(),
            "{file} — first complete {}",
            waiting.join(", ")
        );
    }
    if action == "start" {
        let blocked = integration_blockers(root, item, &items, &mut HashMap::new())?;
        ensure!(
            blocked.is_empty(),
            "{file} — integrate verified prerequisites into this checkout: {}. Commit and verify any accepted local edits before integration.",
            blocked.join(", ")
        );
    }
    if deliver {
        let last = array(&state["history"])
            .iter()
            .rfind(|event| matches!(event["action"].as_str(), Some("verify" | "back")));
        ensure!(
            last.is_some_and(|event| event["action"] == "verify" && event["status"] == "active"),
            "Rerun verify"
        );
        ensure!(
            last.unwrap()["roadmapDigest"] == digest_roadmap(state, &text, &items)?,
            "{file} changed. Rerun verify"
        );
    }
    if action == "back" {
        state
            .as_object_mut()
            .context("Invalid task")?
            .remove("acceptedRow");
    }
    let target = if deliver { Section::Done } else { Section::Now };
    if item.section == target {
        return Ok(None);
    }

    // Keep the last empty line and preserve the file's EOL convention.
    let mut original = text.split('\n').peekable();
    let mut lines = Vec::new();
    while let Some(line) = original.next() {
        let line = if original.peek().is_some() {
            line.strip_suffix('\r').unwrap_or(line)
        } else {
            line
        };
        lines.push(line.to_owned());
    }
    let row = lines.remove(item.index);
    if item.index > 0
        && lines.get(item.index - 1).is_some_and(String::is_empty)
        && lines.get(item.index).is_some_and(String::is_empty)
    {
        lines.remove(item.index);
    }
    let heading = format!("## {}", target.name());
    let header = lines
        .iter()
        .position(|line| line == &heading)
        .context("Missing roadmap section")?;
    let updated = if deliver {
        let focused = array(&state["history"])
            .iter()
            .rfind(|event| event["action"] == "verify")
            .is_some_and(|event| event["verification"]["level"] == "focused");
        let label = if focused {
            "focused checks"
        } else {
            full_check_label(root)?
        };
        let date = chrono::Utc::now().format("%Y-%m-%d");
        let updated = format!("{row} · {label} ✓ {date}");
        state["acceptedRow"] = Value::String(digest(&updated));
        updated
    } else {
        static PROOF: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
            r" · (?:npm run check:ci|pnpm check:ci|native checks|focused checks) ✓ [0-9]{4}-[0-9]{2}-[0-9]{2}$"
        ).unwrap()
        });
        PROOF.replace(&row, "").into_owned()
    };
    if lines.get(header + 1).is_none_or(|line| !line.is_empty()) {
        lines.insert(header + 1, String::new());
    }
    lines.insert(header + 2, updated);
    if lines
        .get(header + 3)
        .is_none_or(|line| line.starts_with("## "))
    {
        lines.insert(header + 3, String::new());
    }
    let output = lines.join(if text.contains("\r\n") { "\r\n" } else { "\n" });
    Ok(Some(Movement {
        file,
        expected: text,
        output,
    }))
}

pub(crate) fn save(movement: Movement) -> Result<()> {
    save_at(Path::new("."), movement)
}

fn save_at(root: &Path, movement: Movement) -> Result<()> {
    let path = root.join(".work/roadmap.lock");
    let mut lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let result = (|| -> Result<()> {
        lock.write_all(movement.output.as_bytes())?;
        drop(lock);
        ensure!(
            roadmap_file(root)? == movement.file && roadmap_source(root)? == movement.expected,
            "{} changed concurrently. Retry the transition",
            movement.file
        );
        fs::rename(&path, root.join(movement.file))?;
        Ok(())
    })();
    if result.is_err()
        && let Err(error) = fs::remove_file(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error.into());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    const ROADMAP: &str = "# Roadmap\n\n## Now\n\n## Next\n\n- `next` (after done) Start next.\n\n## Later\n\n## Ideas\n\n## Done\n\n- `done` Original entry.\n";

    fn fixture(root: &Path, roadmap: &str) {
        fs::write(root.join(FILE), roadmap).unwrap();
        fs::create_dir(root.join(".work")).unwrap();
    }

    fn accepted_task(roadmap: &str) -> Value {
        let row = roadmap
            .lines()
            .find(|line| line.starts_with("- `done`"))
            .unwrap();
        json!({
            "version": 1, "change": "done", "route": "feature", "stage": "deliver",
            "status": "done", "revision": "revision", "acceptedRow": digest(row),
            "history": [
                { "action": "verify", "stage": "verify", "revision": "revision", "status": "active",
                  "verification": { "level": "focused", "steps": [{"name": "Tests", "status": "passed"}] }},
                { "action": "pass", "stage": "deliver", "status": "done", "revision": "revision" }
            ]
        })
    }

    #[test]
    fn read_and_validate_the_same_project() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fixture(root, ROADMAP);
        let state = accepted_task(ROADMAP);
        fs::write(root.join(".work/done.yaml"), state.to_string()).unwrap();
        assert_eq!(run_at(root, "check").unwrap(), "ROADMAP.md ✓ 2\n");
        assert_eq!(
            run_at(root, "next").unwrap(),
            "Next up · next — Start next.\n"
        );

        fs::write(root.join(FILE), ROADMAP.replace("Original", "Edited")).unwrap();
        let error = run_at(root, "check").unwrap_err();
        assert_eq!(
            error.to_string(),
            "ROADMAP.md — done acceptance invalid: Accepted roadmap text changed"
        );
        assert_eq!(
            run_at(root, "status").unwrap(),
            "Next next — Start next. · waiting for done\nNow done — Edited entry. · acceptance invalid — Accepted roadmap text changed\nNo available goals in Next\n"
        );
    }

    #[test]
    fn exact_legacy_checkpoint_preserves_check_but_cannot_unlock_prerequisites() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fixture(root, ROADMAP);
        let mut state = accepted_task(ROADMAP);
        state["history"] = json!([]);
        let raw = state.to_string();
        fs::write(root.join(".work/done.yaml"), &raw).unwrap();
        let snapshot = json!({"version":1,"entries":[{
            "id":"done","status":"done","reason":"Missing or stale verification",
            "checkpoint":digest(&raw),"row":digest("## Done\n- `done` Original entry.")
        }]});
        fs::write(root.join(LEGACY_FILE), snapshot.to_string()).unwrap();
        assert_eq!(run_at(root, "check").unwrap(), "ROADMAP.md ✓ 2\n");
        assert_eq!(
            run_at(root, "next").unwrap(),
            "No available goals in Next\n"
        );

        fs::write(root.join(".work/done.yaml"), format!("{raw}\n")).unwrap();
        assert_eq!(
            run_at(root, "check").unwrap_err().to_string(),
            "ROADMAP.md — done acceptance invalid: Missing or stale verification"
        );
        fs::remove_file(root.join(".work/done.yaml")).unwrap();
        assert_eq!(
            run_at(root, "check").unwrap_err().to_string(),
            "ROADMAP.md — missing historical checkpoint for done"
        );
    }

    #[test]
    fn freeze_history_rejects_busy_writers_and_creates_a_snapshot_once() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fixture(root, ROADMAP);
        let mut state = accepted_task(ROADMAP);
        state["history"] = json!([]);
        let raw = state.to_string();
        fs::write(root.join(".work/done.yaml"), &raw).unwrap();
        let writer = root.join(".work/done.writer");
        fs::write(&writer, "42").unwrap();

        assert_eq!(
            capture_legacy_at(root).unwrap_err().to_string(),
            "Busy workflow writer"
        );
        assert!(!root.join(LEGACY_FILE).exists());
        fs::remove_file(writer).unwrap();

        capture_legacy_at(root).unwrap();
        let entries = legacy_inventory(root).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["checkpoint"], digest(&raw));
        assert!(current_legacy_entry(root, &entries[0], &legacy_rows(root).unwrap()).unwrap());
        assert_eq!(
            capture_legacy_at(root).unwrap_err().to_string(),
            "Legacy history already captured"
        );
    }

    #[test]
    fn worktree_prerequisite_requires_its_verified_commit_in_head() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fixture(root, ROADMAP);
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .args(args)
                .current_dir(root)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "--quiet"]);
        git(&[
            "-c",
            "user.email=roadmap@example.invalid",
            "-c",
            "user.name=Roadmap Test",
            "commit",
            "--quiet",
            "--allow-empty",
            "--no-gpg-sign",
            "-m",
            "Initial",
        ]);
        let mut state = accepted_task(ROADMAP);
        state["worktree"] = json!({});
        let mut write_revision = |revision: &str| {
            state["revision"] = json!(revision);
            state["history"][0]["revision"] = json!(revision);
            state["history"][1]["revision"] = json!(revision);
            fs::write(root.join(".work/done.yaml"), state.to_string()).unwrap();
        };

        write_revision("0000000000000000000000000000000000000000");
        assert_eq!(run_at(root, "check").unwrap(), "ROADMAP.md ✓ 2\n");
        assert_eq!(
            run_at(root, "status").unwrap(),
            "Next next — Start next. · awaiting integration of done\nDone done — Original entry.\nNo available goals in Next\n"
        );

        write_revision(&git(&["rev-parse", "HEAD"]));
        assert_eq!(
            run_at(root, "next").unwrap(),
            "Next up · next — Start next.\n"
        );
    }

    #[test]
    fn workflow_start_move_preserves_crlf_and_checks_concurrent_edits() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let original = ROADMAP.replace('\n', "\r\n");
        fixture(root, &original);
        let mut state = json!({"change":"next","route":"feature","history":[]});
        let movement = transition_at(root, &mut state, "start", "discovery")
            .unwrap()
            .unwrap();
        assert_eq!(state["roadmap"], true);
        let updated = original.replace(
            "\r\n## Next\r\n\r\n- `next` (after done) Start next.\r\n",
            "\r\n- `next` (after done) Start next.\r\n\r\n## Next\r\n",
        );
        assert_eq!(movement.output, updated);
        fs::write(root.join(FILE), format!("{original}\r\n")).unwrap();
        assert_eq!(
            save_at(root, movement).unwrap_err().to_string(),
            "ROADMAP.md changed concurrently. Retry the transition"
        );
        assert!(!root.join(".work/roadmap.lock").exists());
        assert_eq!(
            fs::read_to_string(root.join(FILE)).unwrap(),
            format!("{original}\r\n")
        );
    }

    #[test]
    fn delivery_requires_the_verified_roadmap_and_pin_the_exact_row() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let original = ROADMAP.replace(
            "## Now\n\n## Next\n\n- `next` (after done) Start next.\n",
            "## Now\n\n- `next` (after done) Start next.\n\n## Next\n",
        );
        fixture(root, &original);
        let mut state = json!({"change":"next","route":"feature","roadmap":true,"revision":"revision",
        "history":[{
            "action":"verify","stage":"verify","status":"active","revision":"revision",
            "roadmapDigest":"previous",
            "verification":{"level":"focused","steps":[{"name":"Test","status":"passed"}]}
        }]});
        assert_eq!(delivery_issue(&state, "revision"), None);
        assert_eq!(
            transition_at(root, &mut state, "pass", "deliver")
                .err()
                .unwrap()
                .to_string(),
            "ROADMAP.md changed. Rerun verify"
        );
        state["history"][0]["roadmapDigest"] = json!(digest(&original));
        let movement = transition_at(root, &mut state, "pass", "deliver")
            .unwrap()
            .unwrap();
        save_at(root, movement).unwrap();
        let delivered = fs::read_to_string(root.join(FILE)).unwrap();
        let row = delivered
            .lines()
            .find(|line| line.starts_with("- `next`"))
            .unwrap();
        assert!(row.starts_with("- `next` (after done) Start next. · focused checks ✓ "));
        assert_eq!(state["acceptedRow"], digest(row));
    }

    #[test]
    fn dependency_errors_are_ordered_and_descriptive() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fixture(root, ROADMAP);
        for (dependency, message) in [
            ("missing", "missing dependency missing"),
            ("next", "dependency cycle at next"),
        ] {
            fs::write(
                root.join(FILE),
                ROADMAP.replace("(after done)", &format!("(after {dependency})")),
            )
            .unwrap();
            assert_eq!(
                run_at(root, "check").unwrap_err().to_string(),
                format!("ROADMAP.md — {message}")
            );
        }
    }
}

#[cfg(test)]
mod rust_test_runtime {
    use super::{FILE, run_at};
    use std::fs;
    use tempfile::tempdir;

    const ROADMAP: &str = "# Roadmap\n\n## Now\n\n## Next\n\n- `ship` (after demo) Publish result\n- `demo` Show example\n\n## Later\n\n- `later` Next version\n\n## Ideas\n\n- `idea` Try it\n\n## Done\n";

    #[test]
    fn eligible_goals_and_legacy_dependencies() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let file = root.join(FILE);
        for roadmap in [
            ROADMAP.to_owned(),
            ROADMAP.replace("after demo", "\u{43f}\u{43e}\u{441}\u{43b}\u{435} demo"),
        ] {
            fs::write(&file, &roadmap).unwrap();
            assert_eq!(
                run_at(root, "next").unwrap(),
                "Next up · demo — Show example\n"
            );
            assert_eq!(fs::read(&file).unwrap(), roadmap.as_bytes());
        }

        let empty_next = ROADMAP
            .replace("## Next", "## Next\n\n## Later")
            .replace("## Later\n\n- `later`", "- `later`");
        fs::write(&file, &empty_next).unwrap();
        assert_eq!(
            run_at(root, "next").unwrap(),
            "No available goals in Next\n"
        );
        assert_eq!(fs::read(&file).unwrap(), empty_next.as_bytes());
    }

    #[test]
    fn invalid_roadmaps_fail_without_writes() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let file = root.join(FILE);
        for (roadmap, message) in [
            (ROADMAP.replace("`later`", "`demo`"), "duplicate demo"),
            (
                ROADMAP.replace("after demo", "after missing"),
                "missing dependency missing",
            ),
            (
                ROADMAP.replace("Show example", "(after ship) Show example"),
                "dependency cycle at ship",
            ),
            (ROADMAP.replace("## Done", "## Ideas"), "expected order"),
            (
                ROADMAP.replace("after demo", "after "),
                "invalid dependencies",
            ),
        ] {
            fs::write(&file, &roadmap).unwrap();
            let error = run_at(root, "check").unwrap_err().to_string();
            assert!(
                error.starts_with(FILE) && error.contains(message),
                "{error}"
            );
            assert_eq!(fs::read(&file).unwrap(), roadmap.as_bytes());
        }
    }
}

#[cfg(test)]
mod legacy_acceptance {
    use super::*;
    use serde_json::json;

    #[test]
    fn frozen_debt_never_grants_approval() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::create_dir(root.join(".work"))?;
        let plan = "# Demo\n## Now\n## Next\n- `child` (after old) Child\n## Later\n## Ideas\n## Done\n- `old` Old\n";
        let state = json!({"version":1,"change":"old","status":"done","stage":"deliver","history":[],"roadmap":true});
        let checkpoint = root.join(".work/old.yaml");
        let roadmap = root.join(FILE);
        let check = || run_at(root, "check").unwrap_err().to_string();
        fs::write(&roadmap, plan)?;
        fs::write(&checkpoint, state.to_string())?;
        assert!(check().contains("acceptance invalid"));
        capture_legacy_at(root)?;
        assert!(
            capture_legacy_at(root)
                .unwrap_err()
                .to_string()
                .contains("already captured")
        );
        assert_eq!(array(&debt_at(root)?).len(), 1);
        run_at(root, "check")?;
        assert!(run_at(root, "status")?.contains("Child · waiting for old"));
        assert!(acceptance_issue(&state).is_some());

        fs::remove_file(&checkpoint)?;
        assert!(check().contains("missing historical checkpoint"));
        assert!(run_at(root, "status")?.contains("Child · waiting for old"));
        fs::write(&checkpoint, state.to_string())?;
        fs::write(&roadmap, plan.replace("Old", "Edited"))?;
        assert!(check().contains("acceptance invalid"));
        fs::write(&roadmap, format!("{plan}- `new` False claim\n"))?;
        let mut new = state.clone();
        new["change"] = json!("new");
        new["acceptanceVersion"] = json!(1);
        fs::write(root.join(".work/new.yaml"), new.to_string())?;
        assert!(check().contains("new acceptance invalid"));

        fs::write(&roadmap, plan)?;
        let mut changed = state.clone();
        changed["revision"] = json!("new");
        fs::write(&checkpoint, changed.to_string())?;
        assert!(check().contains("old acceptance invalid"));
        Ok(())
    }

    #[test]
    fn adopted_history_follows_the_managed_roadmap() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::create_dir(root.join(".work"))?;
        fs::create_dir(root.join(".broccoli"))?;
        fs::write(
            root.join(".broccoli/install.json"),
            r#"{"roadmap":".broccoli/ROADMAP.md"}"#,
        )?;
        fs::write(root.join(FILE), "Project")?;
        let roadmap = root.join(".broccoli/ROADMAP.md");
        fs::write(&roadmap, "## Done\n- `demo` Original")?;
        fs::write(
            root.join(".work/demo.yaml"),
            r#"{"version":1,"change":"demo","status":"done","history":[]}"#,
        )?;
        capture_legacy_at(root)?;
        assert_eq!(array(&debt_at(root)?).len(), 1);
        fs::write(&roadmap, "## Done\n- `demo` Edited")?;
        assert_eq!(debt_at(root)?, json!([]));
        Ok(())
    }
}
