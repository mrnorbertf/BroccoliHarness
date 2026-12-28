use super::*;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::io::Write;

fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}
pub(super) struct PidLock(String);
impl Drop for PidLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
pub(super) enum Lock {
    Pid { _guard: PidLock },
    Pooled { _guard: capacity::Lock },
}
pub(super) fn lock(id: &str, action: &str) -> Result<Lock> {
    ensure!(
        fs::symlink_metadata(".work")?.is_dir(),
        "Expected a local .work directory"
    );
    if capacity::pooled(Path::new("."))? {
        return Ok(Lock::Pooled {
            _guard: capacity::locked(Path::new("."), id, action)?,
        });
    }
    let path = format!(".work/{id}.writer");
    let mut f = fs::File::create_new(&path)
        .with_context(|| format!("Busy checkpoint. Check writer PID in {path} and retry"))?;
    let guard = PidLock(path);
    write!(f, "{}", std::process::id())?;
    Ok(Lock::Pid { _guard: guard })
}
fn assigned(e: &V) -> bool {
    matches!(e["action"].as_str(), Some("work" | "finish" | "cancel"))
}
// JSON.stringify uses decimal notation for numbers in [1e-6, 1e21).
fn canonical(value: &V) -> String {
    match value {
        V::Object(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(k, v)| format!("{}:{}", json!(k), canonical(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        V::Number(n) => n
            .as_f64()
            .map(crate::report::number)
            .unwrap_or_else(|| n.to_string()),
        _ => value.to_string(),
    }
}
pub(super) fn check_expected(s: &V, sha: &str) -> Result<()> {
    if let Ok(expected) = std::env::var("BROCCOLI_EXPECT") {
        let actual = json!([list(&s["history"]).len(), sha]).to_string();
        ensure!(
            expected.is_empty() || expected == actual,
            "Checkpoint or candidate changed"
        )
    }
    Ok(())
}

pub(super) fn client_event(row: &mut V, e: &mut V, s: &V, sha: &str) -> Result<bool> {
    let history = list(&s["history"]);
    let index = history
        .iter()
        .rposition(|event| !assigned(event))
        .context("Missing initial stage")?;
    ensure!(
        e.as_object()
            .context("Invalid client event")?
            .keys()
            .all(|k| matches!(
                k.as_str(),
                "id" | "action"
                    | "stage"
                    | "agent"
                    | "attempt"
                    | "role"
                    | "result"
                    | "revision"
                    | "launchId"
                    | "usage"
            )),
        "Invalid client event fields"
    );
    let id = e["id"].as_str().context("Expected a stable event ID")?;
    ensure!(
        Regex::new(r"^[a-zA-Z0-9_.:/-]{1,160}$")?.is_match(id),
        "Expected a stable event ID"
    );
    row["eventId"] = json!(id);
    if let Some(usage) = e.get("usage") {
        crate::report::usage_valid(usage)?;
        row["usage"] = usage.clone();
    }
    ensure!(
        e["action"] != "pass" || e.get("agent").is_none() || e["agent"] == "lead",
        "Only the lead can advance a stage"
    );
    ensure!(
        !assigned(e) || e["agent"].is_string(),
        "Expected an agent ID"
    );
    ensure!(
        e["action"] != "work" || e["role"].is_string(),
        "Expected a role"
    );
    e.sort_all_objects();
    let digest = hash(&canonical(e));
    if let Some(prior) = history.iter().find(|old| old["eventId"] == e["id"]) {
        ensure!(prior["eventDigest"] == digest, "Conflicting event ID");
        return Ok(false);
    }
    ensure!(
        e["stage"] == s["stage"] && e["attempt"] == index,
        "Stale stage or attempt. Read handoff"
    );
    ensure!(
        e["revision"] == sha
            || (matches!(e["action"].as_str(), Some("cancel" | "block"))
                && (e["revision"].is_null() || e["revision"] == "")),
        "Stale or missing revision. Read handoff"
    );
    row["eventDigest"] = json!(digest);
    if let Some(launch) = e.get("launchId") {
        row["launchId"] = launch.clone()
    }

    ensure!(
        e["result"].as_str().is_some_and(|v| !v.trim().is_empty()),
        "Expected a client result"
    );
    capacity::check_queued_event(s, row)?;
    Ok(true)
}
enum Update {
    Saved,
    AlreadyRecorded,
    Withdrawn,
}
fn update(
    s: &mut V,
    args: &[String],
    event: Option<V>,
    sha: &str,
    ticket: Option<&str>,
) -> Result<Update> {
    let history = s["history"].as_array().context("Invalid checkpoint")?;
    let index = history
        .iter()
        .rposition(|e| !assigned(e))
        .context("Missing initial stage")?;
    let mut row = json!({"at":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true),"stage":s["stage"]});
    let input = if let Some(mut e) = event {
        if !client_event(&mut row, &mut e, s, sha)? {
            return Ok(Update::AlreadyRecorded);
        }
        e
    } else {
        let work = args[0] == "work";
        ensure!(
            args.len() == if work { 5 } else { 4 },
            "Pass the goal, evidence or reason and next action as one argument"
        );
        let mut v = json!({"action":args[0],"agent":args[2],"result":args.last()});
        if work {
            v["role"] = json!(args[3])
        }
        v
    };
    let action = input["action"].as_str().context("Missing action")?;
    let agent = input["agent"].as_str().context("Expected an agent ID")?;
    ensure!(assigned(&input), "Unsupported client action");
    ensure!(
        Regex::new(
            r"^(?:[a-zA-Z0-9][a-zA-Z0-9_-]{0,99}|/root(?:/[a-zA-Z0-9][a-zA-Z0-9_-]{0,99})+)$"
        )?
        .is_match(agent),
        "Invalid agent ID"
    );
    let mut previous = history[index + 1..]
        .iter()
        .rev()
        .filter(|e| e["agent"] == agent);
    let active = previous.next().filter(|e| e["action"] == "work");
    ensure!(s["status"] == "active", "Task blocked");
    if action == "cancel"
        && active.is_none()
        && row.get("eventId").is_none()
        && input["result"]
            .as_str()
            .is_some_and(|note| !note.trim().is_empty())
        && capacity::withdraw(s, agent)?
    {
        return Ok(Update::Withdrawn);
    }
    let role = if action == "work" {
        input["role"].as_str().context("Expected a role")?
    } else {
        let old = active.context("No active assignment")?;
        if row.get("eventId").is_some() {
            ensure!(
                old["eventId"].is_string(),
                "Expected an active client launch"
            );
            ensure!(
                input.get("role").is_none() || input["role"] == old["role"],
                "Client role differs from launch"
            );
            ensure!(
                (input.get("launchId").is_none() && !previous.any(|e| e["action"] == "work"))
                    || input["launchId"] == old["eventId"],
                "Expected launchId matching the active client launch"
            );
        }
        old["role"].as_str().context("Unknown role")?
    };
    let external = s["stage"] == "verify"
        && role == "reviewer"
        && (!s["failedExpectations"].is_null()
            || ((!s["adaptive"].is_null() || !s["recovery"].is_null()) && has(&s["roles"], role)));
    ensure!(
        s["mode"] != "solo" || agent == "lead" || external,
        "Solo allows only lead"
    );
    ensure!(
        !role.is_empty()
            && role.bytes().all(|c| c.is_ascii_lowercase())
            && Path::new(&role_path(role)?).is_file(),
        "Unknown role"
    );
    if let Some(old) = active {
        ensure!(
            action != "work" || row.get("eventId").is_none(),
            "Assignment already active"
        );
        ensure!(old["role"] == role, "Finish the current assignment first");
    }
    let role = role.to_owned();
    let note = input["result"]
        .as_str()
        .context("Expected a client result")?
        .trim();
    ensure!(!note.is_empty(), "Expected a client result");
    row["agent"] = json!(agent);
    row["role"] = json!(role);
    if action == "work" && !capacity::admit(s, &row, note, sha, ticket)? {
        return Ok(Update::AlreadyRecorded);
    }
    if let Ok(thread) = std::env::var("CODEX_THREAD_ID")
        && !thread.is_empty()
    {
        let session = hash(&thread);
        row["context"] = json!(&hash(&format!("{}:{session}", args[1]))[..16]);
        s["session"] = json!(session);
    }
    row["action"] = json!(action);
    row["status"] = json!("active");
    row["revision"] = json!(sha);
    row["result"] = json!(note);
    s["next"] = json!(stage_path(s["stage"].as_str().context("Missing stage")?)?);
    s["history"]
        .as_array_mut()
        .context("Invalid history")?
        .push(row);
    Ok(Update::Saved)
}
pub(super) fn run(args: &[String]) -> Result<bool> {
    capacity::prepare(args, run_once)
}

fn run_once(args: &[String], ticket: Option<&str>) -> Result<bool> {
    let id = args.get(1).context("Expected a task slug")?;
    ensure!(
        Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(id),
        "Expected a task slug"
    );
    let mut event = if args[0] == "event" {
        ensure!(args.len() == 3, "Expected one client event");
        let e: V = serde_json::from_str(&args[2])?;
        if e["action"] == "pass" {
            return stages::pass_event(id, e);
        }
        ensure!(
            assigned(&e) || e["action"] == "block",
            "Unsupported client action"
        );
        Some(e)
    } else {
        None
    };
    let _guard = lock(id, &args[0])?;
    let path = format!(".work/{id}.yaml");
    let mut s = yaml(&path)?;
    ensure!(
        s["version"] == 1 && s["change"] == *id && s["history"].is_array(),
        "Invalid checkpoint"
    );
    if s["mode"].is_null() {
        s["mode"] = json!("auto");
    }
    ensure!(
        matches!(s["mode"].as_str(), Some("team" | "auto" | "solo")),
        "Invalid mode"
    );
    let stages = task_stages(&s)?;
    ensure!(stages.iter().any(|x| s["stage"] == *x), "Invalid stage");
    validate(&s, &stages)?;
    if args[0] == "resume" && roadmap::legacy_issue(&s)?.is_some() {
        drop(_guard);
        return stages::run(args);
    }
    let closed = s["status"] == "done";
    let sha = if closed {
        s["revision"]
            .as_str()
            .context("Missing revision")?
            .to_owned()
    } else {
        let root = revision::directory(&s)?;
        pinned(&s, &root)?;
        revision::revision(&root)?
    };
    check_expected(&s, &sha)?;
    if args[0] == "observe" {
        super::handoff::observe(&mut s, &sha, &args[2..])?;
        save(&path, &s)?;
        return Ok(true);
    }
    if closed {
        if let Some(e) = event.as_mut()
            && !client_event(&mut json!({}), e, &s, &sha)?
        {
            println!("Already recorded");
            return Ok(true);
        }
        bail!("Route completed");
    }
    let reg = yaml(".agents/skill-sources.yaml")?;
    let mut actor = json!({});
    let translated;
    let args = if let Some(mut e) = event.clone().filter(|e| e["action"] == "block") {
        if !client_event(&mut actor, &mut e, &s, &sha)? {
            println!("Already recorded");
            return Ok(true);
        }
        translated = [
            "block".to_owned(),
            id.clone(),
            e["result"].as_str().context("Missing result")?.to_owned(),
        ];
        &translated[..]
    } else {
        args
    };
    let transition = matches!(args[0].as_str(), "block" | "resume");
    if transition {
        ensure!(
            args.len() == 3 && !args[2].trim().is_empty(),
            "Pass the goal, evidence or reason and next action as one argument"
        );
        let blocked = args[0] == "block";
        ensure!(blocked || s["status"] == "blocked", "Task is not blocked");
        let note = args[2].trim();
        let stage = s["stage"].as_str().context("Missing stage")?.to_owned();
        if blocked {
            s.as_object_mut()
                .context("Invalid checkpoint")?
                .remove("focused");
        }
        if let Ok(thread) = std::env::var("CODEX_THREAD_ID")
            && !thread.is_empty()
        {
            s["session"] = json!(hash(&thread))
        }
        s["status"] = json!(if blocked { "blocked" } else { "active" });
        s["next"] = if blocked {
            json!(note)
        } else {
            json!(stage_path(&stage)?)
        };
        s["revision"] = json!(sha);
        let mut row = json!({"at":chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true),"stage":stage,"action":args[0],"status":s["status"],"revision":sha,"result":note});
        row.as_object_mut()
            .unwrap()
            .extend(actor.as_object().unwrap().clone());
        s["history"]
            .as_array_mut()
            .context("Invalid checkpoint")?
            .push(row);
    } else {
        match update(&mut s, args, event, &sha, ticket)? {
            Update::Saved => {}
            Update::AlreadyRecorded => {
                println!("Already recorded");
                return Ok(true);
            }
            Update::Withdrawn => {
                println!("Queued request withdrawn");
                return Ok(true);
            }
        }
    }
    save(&path, &s)?;
    println!(
        "{path} {} {} {}",
        s["status"].as_str().unwrap_or_default(),
        s["stage"].as_str().unwrap_or_default(),
        s["next"].as_str().unwrap_or_default()
    );
    if transition {
        crate::feedback::record_feedback(&s);
    }
    if s["status"] == "active" {
        next(id, &s, &reg)?;
    }
    Ok(true)
}

pub(super) fn save(path: &str, s: &V) -> Result<()> {
    commit(path, s, None)
}
pub(super) fn commit(path: &str, s: &V, movement: Option<roadmap::Movement>) -> Result<()> {
    let bytes = serde_saphyr::to_string(s)?;
    ensure!(
        serde_saphyr::from_str::<V>(&bytes)? == *s,
        "Checkpoint cannot round trip"
    );
    let mut tmp = tempfile::NamedTempFile::new_in(".work")?;
    tmp.write_all(bytes.as_bytes())?;
    tmp.as_file().sync_all()?;
    if let Some(m) = movement {
        roadmap::save(m)?
    }
    tmp.persist(path)?;
    Ok(())
}
