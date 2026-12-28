use super::{V, json, list, revision, roadmap};
use anyhow::{Context, Result, ensure};
use chrono::Utc;
use indexmap::IndexMap;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fmt, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const CONFIG: &str = ".work/specialist-limit";
const QUEUE: &str = ".work/specialist-queue.json";
const PROJECT: &str = ".work/specialists.sqlite";
const EXPIRES_MS: i64 = 300_000;
const STALE: &str = "Request withdrawn or stale. Read handoff";

fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn single_link(stat: &fs::Metadata) -> bool {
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

fn regular(root: &Path, name: &str) -> Result<bool> {
    let Some(stat) = metadata(&root.join(name))? else {
        return Ok(false);
    };
    ensure!(
        stat.is_file() && single_link(&stat),
        "Expected a regular local file at {name}"
    );
    Ok(true)
}

fn file_text(root: &Path, name: &str) -> Result<String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut file = options.open(root.join(name))?;
    let stat = file.metadata()?;
    ensure!(
        stat.is_file() && single_link(&stat),
        "Expected a regular local file at {name}"
    );
    let mut raw = Vec::new();
    file.read_to_end(&mut raw)?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

pub(super) fn pooled(root: &Path) -> Result<bool> {
    if !regular(root, CONFIG)? {
        return Ok(false);
    }
    ensure!(
        metadata(&root.join(".work"))?.is_some_and(|stat| stat.is_dir()),
        "Expected a local .work directory"
    );
    Ok(true)
}

pub(super) struct Lock {
    _project: Option<Connection>,
    _writer: Connection,
}

fn sqlite_lock(root: &Path, path: &str) -> Result<Connection> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        regular(root, &format!("{path}{suffix}"))?;
    }
    open_sqlite(root, path, Duration::from_secs(30))
}

fn open_sqlite(root: &Path, path: &str, timeout: Duration) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    // SQLite checks parent components with NOFOLLOW as well as the leaf.
    let connection = Connection::open_with_flags(root.canonicalize()?.join(path), flags)?;
    connection.busy_timeout(timeout)?;
    connection.execute_batch("BEGIN IMMEDIATE")?;
    Ok(connection)
}

pub(crate) fn probe_writer(root: &Path, file: &str) -> Result<()> {
    let path = format!(".work/{file}");
    for suffix in ["", "-journal", "-wal", "-shm"] {
        regular(root, &format!("{path}{suffix}"))
            .with_context(|| format!("Unsafe writer database: {file}{suffix}"))?;
    }
    open_sqlite(root, &path, Duration::ZERO).with_context(|| format!("Busy workflow: {file}"))?;
    Ok(())
}

pub(super) fn locked(root: &Path, id: &str, action: &str) -> Result<Lock> {
    let writer = sqlite_lock(root, &format!(".work/{id}.writer.sqlite"))?;
    let project = if matches!(action, "start" | "event" | "work" | "finish" | "cancel") {
        Some(sqlite_lock(root, PROJECT)?)
    } else {
        None
    };
    Ok(Lock {
        _project: project,
        _writer: writer,
    })
}

fn number(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    let value = match text.get(..2) {
        Some("0x" | "0X") => u64::from_str_radix(&text[2..], 16).ok()? as f64,
        Some("0b" | "0B") => u64::from_str_radix(&text[2..], 2).ok()? as f64,
        Some("0o" | "0O") => u64::from_str_radix(&text[2..], 8).ok()? as f64,
        _ => text.parse::<f64>().ok()?,
    };
    (value.abs() <= 9_007_199_254_740_991.0 && value.fract() == 0.0).then_some(value as i64)
}

pub(super) fn prepare(
    args: &[String],
    op: impl Fn(&[String], Option<&str>) -> Result<bool>,
) -> Result<bool> {
    let root = Path::new(".");
    if !pooled(root)? {
        return op(args, None);
    }
    let has_wait = matches!(
        (args.first().map(String::as_str), args.len()),
        (Some("event"), 5) | (Some("work"), 7)
    ) && args[args.len() - 2] == "--wait";
    let (wait, args) = if has_wait {
        let wait = number(&args[args.len() - 1])
            .filter(|wait| (0..=3600).contains(wait))
            .context("Expected --wait seconds up to 3600")?;
        (Duration::from_secs(wait as u64), &args[..args.len() - 2])
    } else {
        (Duration::ZERO, args)
    };
    let deadline = Instant::now() + wait;
    let mut ticket = None;
    loop {
        match op(args, ticket.as_deref()) {
            Ok(result) => return Ok(result),
            Err(error) => {
                let Some(waiting) = error.downcast_ref::<Waiting>() else {
                    return Err(error);
                };
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(error);
                }
                if ticket.is_none() {
                    eprintln!("{waiting}");
                }
                ticket = Some(waiting.ticket.clone());
                thread::sleep(remaining.min(Duration::from_secs(1)));
            }
        }
    }
}

#[derive(Debug)]
struct Waiting {
    position: usize,
    ticket: String,
}

impl fmt::Display for Waiting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Queued at position {}. Retry the same request within five minutes",
            self.position
        )
    }
}

impl std::error::Error for Waiting {}

fn requests(root: &Path) -> Result<Vec<V>> {
    if regular(root, QUEUE)? {
        Ok(serde_json::from_str(&file_text(root, QUEUE)?)?)
    } else {
        Ok(Vec::new())
    }
}

fn save(root: &Path, queue: &[V]) -> Result<()> {
    let mut tempfile = tempfile::NamedTempFile::new_in(root.join(".work"))?;
    serde_json::to_writer(&mut tempfile, queue)?;
    tempfile.flush()?;
    tempfile.persist(root.join(QUEUE))?;
    Ok(())
}

fn attempt(state: &V) -> i64 {
    list(&state["history"])
        .iter()
        .rposition(|event| !matches!(event["action"].as_str(), Some("work" | "finish" | "cancel")))
        .map_or(-1, |index| index as i64)
}

fn offset(value: &V, max: usize) -> usize {
    match value.as_i64() {
        Some(value) if value < 0 => max.saturating_sub(value.unsigned_abs() as usize),
        Some(value) => (value as usize).min(max),
        None => 0,
    }
}

fn crew(state: &V) -> IndexMap<Option<&str>, &V> {
    list(&state["history"])[(attempt(state) + 1) as usize..]
        .iter()
        .map(|event| (event["agent"].as_str(), event))
        .collect()
}

fn live(row: &V, now: i64) -> bool {
    row["seen"]
        .as_i64()
        .is_some_and(|seen| now.saturating_sub(seen) <= EXPIRES_MS)
}

pub(super) fn check_queued_event(state: &V, actor: &V) -> Result<()> {
    check_at(Path::new("."), state, actor, Utc::now().timestamp_millis())
}

fn check_at(root: &Path, state: &V, actor: &V, now: i64) -> Result<()> {
    if !pooled(root)? || actor.get("eventId").is_none() {
        return Ok(());
    }
    let prior = requests(root)?.into_iter().find(|row| {
        row["change"] == state["change"]
            && row["eventId"] == actor["eventId"]
            && row["attempt"] == attempt(state)
            && live(row, now)
    });
    ensure!(
        prior.is_none_or(|prior| prior["eventDigest"] == actor["eventDigest"]),
        "Conflicting queued event ID"
    );
    Ok(())
}

pub(super) fn withdraw(state: &V, agent: &str) -> Result<bool> {
    withdraw_at(Path::new("."), state, agent)
}

fn withdraw_at(root: &Path, state: &V, agent: &str) -> Result<bool> {
    if !pooled(root)? {
        return Ok(false);
    }
    let mut queue = requests(root)?;
    let len = queue.len();
    let history = list(&state["history"]);
    queue.retain(|row| {
        row["change"] != state["change"]
            || row["agent"] != agent
            || row["attempt"] != attempt(state)
            || history[offset(&row["offset"], history.len())..]
                .iter()
                .any(|event| event["agent"] == agent)
    });
    if queue.len() == len {
        return Ok(false);
    }
    save(root, &queue)?;
    Ok(true)
}

pub(super) fn admit(
    state: &V,
    actor: &V,
    note: &str,
    sha: &str,
    ticket: Option<&str>,
) -> Result<bool> {
    admit_at(Path::new("."), state, actor, note, sha, ticket)
}

fn admit_at(
    root: &Path,
    state: &V,
    actor: &V,
    note: &str,
    sha: &str,
    ticket: Option<&str>,
) -> Result<bool> {
    if !pooled(root)? {
        return Ok(true);
    }
    let agent = actor["agent"].as_str().context("Expected an agent ID")?;
    let role = &actor["role"];
    let change = &state["change"];
    let stage = &state["stage"];
    let index = attempt(state);
    if !state["adaptive"].is_null() && role == "reviewer" {
        ensure!(
            agent != "lead"
                && !list(&state["history"])
                    .iter()
                    .any(|event| event["agent"] == agent && event["role"] == "implementer"),
            "Expected an independent reviewer"
        );
    }
    if agent == "lead" {
        return Ok(true);
    }
    let pending = requests(root)?;
    if let Some(ticket) = ticket {
        ensure!(
            pending.iter().any(|row| row["ticket"] == ticket
                && row["change"] == *change
                && row["agent"] == agent
                && row["attempt"] == index),
            "{STALE}"
        );
    }
    if let Some(previous) = crew(state)
        .get(&Some(agent))
        .filter(|event| event["action"] == "work")
    {
        ensure!(
            previous["eventId"].is_null() && actor["eventId"].is_null(),
            "Assignment already active"
        );
        ensure!(previous["result"] == note, "Conflicting active assignment");
        return Ok(false);
    }
    let limit = number(&file_text(root, CONFIG)?)
        .filter(|limit| *limit > 0)
        .with_context(|| format!("Expected a positive integer in {CONFIG}"))?;
    let mut tasks = HashMap::new();
    for id in roadmap::task_ids(root)? {
        let task = if *change == id {
            state.clone()
        } else {
            roadmap::load_task(root, &id)?.1
        };
        tasks.insert(id, task);
    }
    let free = tasks
        .values()
        .filter(|task| task["status"] == "active")
        .fold(limit, |free, task| {
            free - crew(task)
                .values()
                .filter(|event| event["action"] == "work" && event["agent"] != "lead")
                .count() as i64
        });
    let now = Utc::now().timestamp_millis();
    let mut checked = HashMap::<&str, Option<PathBuf>>::new();
    let len = pending.len();
    let mut queue: Vec<_> = pending
        .into_iter()
        .filter(|row| {
            let Some(id) = row["change"].as_str() else {
                return false;
            };
            let Some(task) = tasks.get(id) else {
                return false;
            };
            let history = list(&task["history"]);
            let event = row
                .get("eventId")
                .is_some_and(|event| !event.is_null() && event != "");
            if task["status"] != "active"
                || task["stage"] != row["stage"]
                || attempt(task) != row["attempt"]
                || !live(row, now)
                || history[offset(&row["offset"], history.len())..]
                    .iter()
                    .any(|entry| {
                        entry["agent"] == row["agent"]
                            || event && entry["eventId"] == row["eventId"]
                    })
            {
                return false;
            }
            if *change == id {
                return !event || row["revision"] == sha;
            }
            if !event && task["worktree"].is_null() {
                return true;
            }
            let directory = checked
                .entry(tasks.get_key_value(id).unwrap().0)
                .or_insert_with(|| revision::task_dir_at(root, task, true).ok());
            directory.as_ref().is_some_and(|directory| {
                !event
                    || revision::revision(directory)
                        .is_ok_and(|candidate| row["revision"] == candidate)
            })
        })
        .collect();
    let cursor = queue.iter().position(|row| {
        row["change"] == *change
            && (row["agent"] == agent
                || !actor["eventId"].is_null() && row["eventId"] == actor["eventId"])
    });
    if let Some(ticket) = ticket {
        ensure!(
            cursor.is_some_and(|index| queue[index]["ticket"] == ticket),
            "{STALE}"
        );
    }
    let note_digest = format!("{:x}", Sha256::digest(note.as_bytes()));
    let position = if let Some(cursor) = cursor {
        let row = &mut queue[cursor];
        ensure!(
            row["agent"] == agent
                && row["role"] == *role
                && row["eventId"] == actor["eventId"]
                && row["eventDigest"] == actor["eventDigest"]
                && row["noteDigest"] == note_digest,
            "Conflicting queued request"
        );
        row["seen"] = json!(now);
        cursor + 1
    } else {
        let mut row = json!({"change":change,"stage":stage,"attempt":index,"offset":list(&state["history"]).len(),"agent":agent,"role":role});
        for key in ["eventId", "eventDigest"] {
            if let Some(value) = actor.get(key) {
                row[key] = value.clone();
            }
        }
        row["revision"] = json!(sha);
        row["seen"] = json!(now);
        row["ticket"] = json!(uuid::Uuid::new_v4().to_string());
        row["noteDigest"] = json!(note_digest);
        queue.push(row);
        queue.len()
    };
    if position as i64 > free {
        save(root, &queue)?;
        let ticket = queue[position - 1]["ticket"]
            .as_str()
            .context("Invalid queued request")?
            .to_owned();
        return Err(Waiting { position, ticket }.into());
    }
    if len > 0 {
        if cursor.is_none() {
            queue.pop();
        }
        save(root, &queue)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    fn pool() -> TempDir {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join(".work")).unwrap();
        fs::write(dir.path().join(CONFIG), "1\n").unwrap();
        dir
    }

    fn task(root: &Path, id: &str, busy: bool) -> V {
        let mut state = json!({"version":1,"change":id,"status":"active","stage":"implement","history":[{"action":"start"}]});
        if busy {
            state["history"].as_array_mut().unwrap().push(json!({
                "action":"work","agent":"worker","role":"implementer","result":"Edit"
            }));
        }
        fs::write(
            root.join(".work").join(format!("{id}.yaml")),
            state.to_string(),
        )
        .unwrap();
        state
    }

    #[test]
    fn admits_in_queue_order_after_a_durable_assignment_finishes() {
        let dir = pool();
        let root = dir.path();
        let mut first = task(root, "first", true);
        let second = task(root, "second", false);
        let third = task(root, "third", false);
        let actor = json!({"agent":"worker","role":"implementer"});
        let queued = admit_at(root, &second, &actor, "Edit", "rev", None).unwrap_err();
        assert_eq!(queued.downcast_ref::<Waiting>().unwrap().position, 1);
        assert_eq!(
            admit_at(root, &third, &actor, "Edit", "rev", None)
                .unwrap_err()
                .downcast_ref::<Waiting>()
                .unwrap()
                .position,
            2
        );
        assert!(!admit_at(root, &first, &actor, "Edit", "rev", None).unwrap());
        assert_eq!(
            admit_at(root, &first, &actor, "Other", "rev", None)
                .unwrap_err()
                .to_string(),
            "Conflicting active assignment"
        );

        first["history"].as_array_mut().unwrap().push(json!({
            "action":"finish","role":"implementer","agent":"worker"
        }));
        fs::write(root.join(".work/first.yaml"), first.to_string()).unwrap();
        let ticket = queued.downcast_ref::<Waiting>().unwrap().ticket.as_str();
        assert!(admit_at(root, &second, &actor, "Edit", "rev", Some(ticket)).unwrap());
        let third_error = admit_at(root, &third, &actor, "Edit", "rev", None).unwrap_err();
        assert_eq!(third_error.downcast_ref::<Waiting>().unwrap().position, 2);
    }

    #[test]
    fn withdrawn_ticket_cannot_claim_a_new_launch_and_queued_event_ids_bind_payloads() {
        let dir = pool();
        let root = dir.path();
        task(root, "first", true);
        let second = task(root, "second", false);
        let actor = json!({"agent":"worker","role":"implementer","eventId":"client","eventDigest":"original"});
        let error = admit_at(root, &second, &actor, "Edit", "rev", None).unwrap_err();
        let ticket = error.downcast_ref::<Waiting>().unwrap().ticket.as_str();
        let conflicting =
            json!({"agent":"worker","role":"implementer","eventId":"client","eventDigest":"other"});
        let time = Utc::now().timestamp_millis();
        assert!(check_at(root, &second, &actor, time).is_ok());
        assert_eq!(
            check_at(root, &second, &conflicting, time)
                .unwrap_err()
                .to_string(),
            "Conflicting queued event ID"
        );
        assert!(withdraw_at(root, &second, "worker").unwrap());
        assert!(admit_at(root, &second, &conflicting, "Edit", "rev", None).is_err());
        assert_eq!(
            admit_at(root, &second, &actor, "Edit", "rev", Some(ticket))
                .unwrap_err()
                .to_string(),
            STALE
        );
    }

    #[test]
    fn project_lock_is_sqlite_busy_until_the_guard_releases_it() {
        let dir = pool();
        let root = dir.path();
        let lock = locked(root, "first", "work").unwrap();
        let other = Connection::open(root.join(PROJECT)).unwrap();
        other.busy_timeout(Duration::ZERO).unwrap();
        assert!(other.execute_batch("BEGIN IMMEDIATE").is_err());
        drop(lock);
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn linked_queue_and_database_are_rejected() {
        use std::os::unix::fs::symlink;
        let dir = pool();
        let root = dir.path();
        symlink("specialist-limit", root.join(QUEUE)).unwrap();
        assert!(
            requests(root)
                .unwrap_err()
                .to_string()
                .contains("Expected a regular local file")
        );
        symlink("specialist-limit", root.join(PROJECT)).unwrap();
        let Err(error) = locked(root, "first", "work") else {
            panic!("unsafe database opened");
        };
        assert!(error.to_string().contains("Expected a regular local file"));
    }
}
