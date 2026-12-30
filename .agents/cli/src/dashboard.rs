use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::{plan, roadmap};

const DEFAULT_PORT: u16 = 4317;
const REQUEST_LIMIT: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const ACTIVE_CONNECTIONS: usize = 4;
const PENDING_CONNECTIONS: usize = 16;

#[derive(Default)]
struct Board {
    cache: HashMap<String, (SnapshotKey, Value)>,
}

type SnapshotKey = Vec<Option<FileStamp>>;

#[derive(Clone, PartialEq)]
struct FileStamp {
    modified: Option<SystemTime>,
    size: u64,
    #[cfg(unix)]
    inode: u64,
}

fn file_stamp(path: &Path) -> Result<Option<FileStamp>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Ok(Some(FileStamp {
        modified: meta.modified().ok(),
        size: meta.len(),
        #[cfg(unix)]
        inode: meta.ino(),
    }))
}

impl Board {
    fn collect(&mut self, root: &Path) -> Result<Value> {
        let ids = roadmap::task_ids(root)?;
        let present: HashSet<_> = ids.iter().map(String::as_str).collect();
        self.cache.retain(|id, _| present.contains(id.as_str()));
        let roadmap = file_stamp(&root.join("ROADMAP.md"))?;
        let legacy = file_stamp(&root.join(".work/legacy-acceptance.json"))?;
        let mut tasks = Vec::new();
        let mut errors = Vec::new();
        for id in ids {
            match self.current_snapshot(root, &id, roadmap.as_ref(), legacy.as_ref()) {
                Ok(task) => tasks.push(task),
                Err(_) => errors.push(id),
            }
        }
        tasks.sort_by(|a, b| {
            b["events"][0]["at"]
                .as_str()
                .cmp(&a["events"][0]["at"].as_str())
        });
        Ok(json!({"tasks": tasks, "errors": errors}))
    }

    fn current_snapshot(
        &mut self,
        root: &Path,
        id: &str,
        roadmap: Option<&FileStamp>,
        legacy: Option<&FileStamp>,
    ) -> Result<Value> {
        let key = vec![
            file_stamp(&root.join(format!(".work/{id}.yaml")))?,
            file_stamp(&root.join(format!(".work/{id}.events")))?,
            roadmap.cloned(),
            legacy.cloned(),
        ];
        if let Some((seen, cached)) = self.cache.get(id)
            && *seen == key
        {
            return Ok(cached.clone());
        }
        let task = snapshot(root, id)?;
        self.cache.insert(id.to_owned(), (key, task.clone()));
        Ok(task)
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn event_timestamp(value: &Value) -> Option<i64> {
    let at = value.as_str()?;
    DateTime::parse_from_rfc3339(at)
        .map(|date| date.timestamp_millis())
        .or_else(|_| DateTime::parse_from_rfc2822(at).map(|date| date.timestamp_millis()))
        .or_else(|_| {
            NaiveDateTime::parse_from_str(at, "%Y-%m-%dT%H:%M:%S%.f")
                .map(|date| date.and_utc().timestamp_millis())
        })
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(at, "%Y-%m-%d")
                .ok()?
                .and_hms_opt(0, 0, 0)
                .map(|date| date.and_utc().timestamp_millis())
        })
}

fn valid_event(event: &Value) -> bool {
    event_timestamp(&event["at"]).is_some()
        && ["stage", "action", "result"]
            .iter()
            .all(|key| event[*key].is_string())
        && ["agent", "role"]
            .iter()
            .all(|key| event.get(*key).is_none_or(Value::is_string))
}

fn implementation_time(history: &[Value]) -> Option<u64> {
    let mut total: Option<u64> = None;
    for window in history.windows(2) {
        let [from, to] = window else {
            unreachable!("two event window")
        };
        let entering = matches!(from["action"].as_str(), Some("pass" | "back"));
        if to["stage"] == "implement"
            && from["status"] != "blocked"
            && (from["stage"] == "implement" || entering)
            && let (Some(from), Some(to)) =
                (event_timestamp(&from["at"]), event_timestamp(&to["at"]))
            && let Ok(elapsed) = u64::try_from(to - from)
        {
            total = Some(total.unwrap_or_default().saturating_add(elapsed));
        }
    }
    total
}

fn duration(value: &Value) -> Option<u64> {
    if let Some(n) = value.as_u64() {
        return (n < 1 << 53).then_some(n);
    }
    value
        .as_f64()
        .filter(|n| *n >= 0.0 && *n < (1u64 << 53) as f64 && n.fract() == 0.0)
        .map(|n| n as u64)
}

fn verification_timing(event: &Value) -> Option<Value> {
    static SOURCE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^run-[a-zA-Z0-9_-]+$").expect("static expression"));
    if !matches!(
        event["action"].as_str(),
        Some("verify" | "integration" | "series")
    ) {
        return None;
    }
    let timing = &event["verification"];
    let level = timing["level"]
        .as_str()
        .filter(|level| matches!(*level, "focused" | "full"))?;
    let mut result = json!({
        "level": level,
        "reason": timing["reason"].as_str()?,
        "durationMs": duration(&timing["durationMs"])?
    });
    if let Some(source) = duration(&timing["sourceDurationMs"]) {
        result["sourceDurationMs"] = json!(source);
    }
    let steps: Vec<_> = timing["steps"]
        .as_array()?
        .iter()
        .filter_map(|step| {
            let status = step["status"]
                .as_str()
                .filter(|status| matches!(*status, "passed" | "failed" | "reused"))?;
            let mut value = json!({
                "name": step["name"].as_str()?,
                "durationMs": duration(&step["durationMs"])?,
                "status": status,
            });
            crate::check_runner::copy_metrics(step, &mut value);
            if status == "reused"
                && let Some(source) = step["sourceEvidence"]
                    .as_str()
                    .filter(|source| SOURCE.is_match(source))
            {
                value["sourceEvidence"] = json!(source);
            }
            Some(value)
        })
        .collect();
    result["steps"] = json!(steps);
    Some(result)
}

fn copy_fields(data: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|key| {
                data.get(*key)
                    .map(|value| ((*key).to_owned(), value.clone()))
            })
            .collect(),
    )
}

fn task_stages(root: &Path, task: &Value) -> Result<Vec<Value>> {
    let project = plan::Project(root);
    let route = task["route"].as_str().context("Missing route")?;
    let recorded = task["workflowOwners"].as_object();
    let has_workflow = task["workflow"].as_str().is_some_and(|id| !id.is_empty());
    let (owners, names, extension_owners) =
        if has_workflow && task["status"] == "done" && recorded.is_some() {
            let recorded = recorded.context("Missing workflow owners")?;
            (
                IndexMap::new(),
                recorded.keys().cloned().collect::<Vec<_>>(),
                IndexMap::new(),
            )
        } else {
            let owners = plan::base_route(&project, route, false)?;
            let mut names: Vec<_> = owners.keys().cloned().collect();
            let mut extension_owners = IndexMap::new();
            if let Some(id) = task["workflow"].as_str().filter(|id| !id.is_empty()) {
                let extensions = plan::resolve_extensions(&project)?;
                let variant = extensions
                .workflows
                .get(id)
                .filter(|variant| {
                    variant.base == route && task["extensionDigest"] == extensions.digest
                })
                .context(
                    "Workflow extension changed. Restore the pinned configuration before resuming.",
                )?;
                names.clone_from(&variant.stages);
                extension_owners = extensions.owners;
            }
            (owners, names, extension_owners)
        };
    let compact = !has_workflow
        && task["mode"] == "solo"
        && task["size"] == "small"
        && route != "research"
        && list(&task["roles"]).is_empty()
        && list(&task["scope"]).iter().all(|scope| {
            scope
                .as_str()
                .is_some_and(|scope| matches!(scope, "backend" | "web" | "vite" | "e2e"))
        })
        && names.len() == plan::milestones(route)?.len();
    let start = if compact {
        names
            .iter()
            .position(|stage| stage == "implement")
            .context("Missing implement stage")?
    } else {
        0
    };
    names
        .into_iter()
        .skip(start)
        .map(|name| {
            let role = recorded
                .and_then(|owners| owners.get(&name))
                .filter(|role| !role.is_null())
                .cloned()
                .or_else(|| {
                    extension_owners
                        .get(&name)
                        .or_else(|| owners.get(&name))
                        .map(|role| json!(role))
                })
                .context("Missing role")?;
            Ok(json!({"name": name, "role": role}))
        })
        .collect()
}

fn attempt(history: &[Value]) -> i64 {
    history
        .iter()
        .rposition(|event| !matches!(event["action"].as_str(), Some("work" | "finish" | "cancel")))
        .map_or(-1, |index| index as i64)
}

fn event_history(
    root: &Path,
    id: &str,
    task: &Value,
    history: &[Value],
    status: &Value,
) -> Result<(Vec<Value>, Vec<Value>)> {
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9._-]{0,95}$").expect("static expression")
    });
    let attempt_index = attempt(history);
    let mut visit = -1;
    let mut runs = Vec::new();
    let mut events = Vec::new();
    for (index, event) in history.iter().enumerate() {
        let mut data = copy_fields(
            event,
            &[
                "at", "stage", "action", "result", "agent", "role", "context",
            ],
        );
        if let Some(timing) = verification_timing(event) {
            runs.push(timing.clone());
            data["verification"] = timing;
        }
        if !matches!(event["action"].as_str(), Some("work" | "finish" | "cancel")) {
            visit = index as i64;
        }
        data["attempt"] = json!(visit);
        data["current"] = json!(
            status == "active" && index as i64 > attempt_index && event["stage"] == task["stage"]
        );
        events.push(data);
    }

    let file = root.join(format!(".work/{id}.events"));
    if fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file()) {
        let bytes = fs::read(file)?;
        let content = String::from_utf8_lossy(&bytes);
        for line in content.lines().filter(|line| !line.is_empty()) {
            let Ok(event) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if !valid_event(&event) || event["at"].as_str() < history[0]["at"].as_str() {
                continue;
            }
            let mut data = copy_fields(
                &event,
                &["at", "stage", "action", "result", "agent", "role"],
            );
            data["codex"] = json!(true);
            if let Some(attempt) = event["attempt"].as_i64() {
                data["attempt"] = json!(attempt);
            }
            if let Some(model) = event["model"]
                .as_str()
                .filter(|model| MODEL.is_match(model))
            {
                data["model"] = json!(model);
            }
            if let Some(context) = event.get("context") {
                data["context"] = context.clone();
            }
            data["current"] = json!(
                status == "active"
                    && event["attempt"].as_i64() == Some(attempt_index)
                    && event["stage"] == task["stage"]
            );
            events.push(data);
        }
    }
    events.sort_by(|a, b| a["at"].as_str().cmp(&b["at"].as_str()));
    Ok((events, runs))
}

fn stage_execution(stages: &mut [Value], events: &mut [Value]) -> (Vec<Value>, Value) {
    static CONTEXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-f0-9]{16}$").expect("static expression"));
    let mut chats = HashMap::new();
    let mut visits: HashMap<String, HashMap<Option<i64>, usize>> = HashMap::new();
    let mut jobs = IndexMap::new();
    let mut assignments = HashMap::new();
    let mut confirmed = HashSet::new();
    let mut reported = HashSet::new();
    for event in events {
        let context = event
            .as_object_mut()
            .and_then(|event| event.shift_remove("context"));
        let Some(agent) = event["agent"]
            .as_str()
            .filter(|agent| !agent.is_empty())
            .map(str::to_owned)
        else {
            continue;
        };
        let chat = context.and_then(|context| {
            let name = context.as_str().filter(|name| CONTEXT.is_match(name))?;
            let next = chats.len() + 1;
            Some(*chats.entry(name.to_owned()).or_insert(next))
        });
        if let Some(chat) = chat {
            event["chat"] = json!(chat);
        }
        let stage = event["stage"].as_str().unwrap_or_default().to_owned();
        let attempt = event["attempt"].as_i64();
        let history = visits.entry(stage.clone()).or_default();
        let next = history.len() + 1;
        let visit = *history.entry(attempt).or_insert(next);
        let codex = event["codex"] == true;
        let action = event["action"].as_str().unwrap_or_default();
        let assignment = (stage.clone(), attempt, agent.clone());
        if !codex && action == "work" {
            assignments.insert(assignment.clone(), chat);
        }
        let closing = !codex && matches!(action, "finish" | "cancel");
        let chat = if closing {
            assignments.remove(&assignment).unwrap_or(chat)
        } else {
            chat
        };
        let identity = (chat, agent.clone());
        let key = (stage.clone(), attempt, identity.clone());
        let job: &mut Map<String, Value> = jobs.entry(key).or_insert_with(|| {
            let mut job = Map::new();
            job.insert("agent".into(), json!(agent));
            job.insert("stage".into(), json!(stage));
            if let Some(chat) = chat {
                job.insert("chat".into(), json!(chat));
            }
            job.insert("visit".into(), json!(visit));
            job.insert("current".into(), event["current"].clone());
            job.insert("roles".into(), json!([]));
            job.insert("models".into(), json!([]));
            job.insert("confirmed".into(), json!(false));
            job
        });
        job.insert("at".into(), event["at"].clone());
        if let Some(role) = event["role"].as_str().filter(|role| !role.is_empty())
            && let Some(roles) = job.get_mut("roles").and_then(Value::as_array_mut)
            && !roles.iter().any(|value| value == role)
        {
            roles.push(json!(role));
        }
        if codex {
            job.insert("observed".into(), json!(true));
            if let Some(model) = event["model"].as_str()
                && let Some(models) = job.get_mut("models").and_then(Value::as_array_mut)
                && !models.iter().any(|value| value == model)
            {
                models.push(json!(model));
            }
            if action == "spawn" && agent != "lead" {
                job.insert("confirmed".into(), json!(true));
                confirmed.insert(identity.clone());
            }
            job.insert("tool".into(), event["result"].clone());
            if !job.contains_key("role")
                && let Some(role) = event.get("role")
            {
                job.insert("role".into(), role.clone());
            }
            if !matches!(
                job.get("action").and_then(Value::as_str),
                Some("finish" | "cancel")
            ) {
                job.insert("action".into(), json!(action));
            }
        } else {
            if let Some(role) = event.get("role") {
                job.insert("role".into(), role.clone());
            } else {
                job.shift_remove("role");
            }
            job.insert("result".into(), event["result"].clone());
            job.insert("action".into(), json!(action));
            if action != "work" {
                job.shift_remove("tool");
            }
        }
        if agent != "lead" {
            reported.insert(identity);
        }
    }
    let jobs: Vec<_> = jobs.into_values().map(Value::Object).collect();
    for stage in stages {
        stage["participants"] = json!(
            jobs.iter()
                .filter(|job| job["stage"] == stage["name"])
                .collect::<Vec<_>>()
        );
    }
    let crew = jobs
        .into_iter()
        .filter(|job| job["current"] == true)
        .collect();
    (
        crew,
        json!({"chats": chats.len(), "confirmed": confirmed.len(), "reported": reported.len()}),
    )
}

fn snapshot(root: &Path, id: &str) -> Result<Value> {
    let (_, task) = roadmap::load_task(root, id)?;
    let issue = if task["status"] == "done" {
        roadmap::completion_issue(&task)?
    } else {
        None
    };
    let debt = roadmap::legacy_issue(&task)?;
    let needs_reverification =
        debt.as_deref().is_some_and(|reason| !reason.is_empty()) && task["status"] == "done";
    let status = if issue.is_some() || needs_reverification {
        json!("blocked")
    } else {
        task["status"].clone()
    };
    let mut stages = task_stages(root, &task)?;
    let history = list(&task["history"]);
    ensure!(
        task["goal"].is_string()
            && stages.iter().any(|stage| stage["name"] == task["stage"])
            && matches!(status.as_str(), Some("active" | "blocked" | "done"))
            && !history.is_empty()
            && history.iter().all(valid_event),
        "Invalid state"
    );
    let mode = if task["mode"].is_null() {
        "auto"
    } else {
        task["mode"].as_str().context("Modes: solo, auto, team")?
    };
    ensure!(
        matches!(mode, "solo" | "auto" | "team"),
        "Modes: solo, auto, team"
    );
    let (mut events, runs) = event_history(root, id, &task, history, &status)?;
    if let Some(issue) = issue.filter(|_| !needs_reverification)
        && let Some(last) = events.iter_mut().rfind(|event| event["codex"] != true)
    {
        last["result"] = json!(format!(
            "Acceptance blocked — {issue}. Recorded result — {}",
            last["result"].as_str().unwrap_or_default()
        ));
    }
    let (crew, execution) = stage_execution(&mut stages, &mut events);
    let mut data = json!({
        "id": id,
        "goal": task["goal"],
        "stage": task["stage"],
        "status": status,
    });
    if let Some(debt) = debt {
        data["acceptanceDebt"] = json!(debt);
    }
    if needs_reverification {
        data["needsReverification"] = json!(true);
    }
    data["mode"] = json!(mode);
    if matches!(task["size"].as_str(), Some("small" | "medium" | "large")) {
        data["size"] = task["size"].clone();
    }
    data["route"] = task["route"].clone();
    data["stages"] = json!(stages);
    data["crew"] = json!(crew);
    data["execution"] = execution;
    data["events"] = json!(events.into_iter().rev().take(100).collect::<Vec<_>>());
    if let Some(latest) = runs.last() {
        let mut timing = json!({});
        if let Some(elapsed) = implementation_time(history) {
            timing["implementationMs"] = json!(elapsed);
        }
        let elapsed = runs
            .iter()
            .filter_map(|run| run["durationMs"].as_u64())
            .fold(0_u64, u64::saturating_add);
        timing["verificationMs"] = json!(elapsed);
        timing["attempts"] = json!(runs.len());
        timing["latest"] = latest.clone();
        data["timing"] = timing;
    }
    Ok(data)
}

struct Server {
    root: PathBuf,
    assets: PathBuf,
    host: String,
    origin: String,
    board: Mutex<Board>,
}

fn reply(stream: &mut TcpStream, status: u16, body: &[u8], mime: Option<&str>) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        _ => unreachable!("known HTTP status"),
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\n\
         Cache-Control: no-store\r\n\
         Content-Security-Policy: default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\n\
         Connection: close\r\n"
    )?;
    if let Some(mime) = mime {
        write!(stream, "Content-Type: {mime}\r\n")?;
    }
    if status != 204 {
        write!(stream, "Content-Length: {}\r\n", body.len())?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(body)
}

fn dispatch(
    server: &Server,
    stream: &mut TcpStream,
    request: &httparse::Request<'_, '_>,
) -> io::Result<()> {
    let header = |name: &'static str| {
        request
            .headers
            .iter()
            .filter(move |header| header.name.eq_ignore_ascii_case(name))
    };
    let mut hosts = header("Host");
    let host_ok = hosts
        .next()
        .is_some_and(|header| header.value == server.host.as_bytes())
        && hosts.next().is_none();
    let origin_ok = header("Origin")
        .all(|header| header.value.is_empty() || header.value == server.origin.as_bytes());
    let path = request.path.unwrap_or_default();
    let cross_site = header("Sec-Fetch-Site").any(|header| header.value == b"cross-site");
    if !host_ok || !origin_ok || (path != "/" && cross_site) {
        return reply(stream, 403, &[], None);
    }
    if request.method != Some("GET") {
        return reply(stream, 405, &[], None);
    }
    let (asset, mime) = match path {
        "/favicon.ico" => return reply(stream, 204, &[], None),
        "/api/tasks" => {
            let result = server
                .board
                .lock()
                .map_err(|_| anyhow::anyhow!("Dashboard cache unavailable"))
                .and_then(|mut cache| cache.collect(&server.root))
                .and_then(|board| Ok(serde_json::to_vec(&board)?));
            return match result {
                Ok(body) => reply(stream, 200, &body, Some("application/json")),
                Err(_) => reply(stream, 500, &[], None),
            };
        }
        "/" => ("index.html", "text/html; charset=utf-8"),
        "/dashboard.js" => ("dashboard.js", "text/javascript; charset=utf-8"),
        "/dashboard.css" => ("dashboard.css", "text/css; charset=utf-8"),
        _ => return reply(stream, 404, &[], None),
    };
    let full = server.assets.join(asset);
    if !fs::symlink_metadata(&full).is_ok_and(|meta| meta.is_file()) {
        return reply(stream, 500, &[], None);
    }
    match fs::read(full) {
        Ok(body) => reply(stream, 200, &body, Some(mime)),
        Err(_) => reply(stream, 500, &[], None),
    }
}

fn connection(server: &Server, mut stream: TcpStream) -> io::Result<()> {
    stream.set_write_timeout(Some(REQUEST_TIMEOUT))?;
    let now = Instant::now();
    let mut bytes = [0; REQUEST_LIMIT];
    let mut read = 0;
    while read < bytes.len() {
        let Some(left) = REQUEST_TIMEOUT
            .checked_sub(now.elapsed())
            .filter(|left| !left.is_zero())
        else {
            return Ok(());
        };
        stream.set_read_timeout(Some(left))?;
        let n = stream.read(&mut bytes[read..])?;
        if n == 0 {
            return Ok(());
        }
        read += n;
        let mut headers = [httparse::EMPTY_HEADER; 100];
        let mut request = httparse::Request::new(&mut headers);
        match request.parse(&bytes[..read]) {
            Ok(httparse::Status::Complete(_)) => return dispatch(server, &mut stream, &request),
            Ok(httparse::Status::Partial) => {}
            Err(httparse::Error::TooManyHeaders) => return reply(&mut stream, 431, &[], None),
            Err(_) => return reply(&mut stream, 400, &[], None),
        }
    }
    reply(&mut stream, 431, &[], None)
}

fn port(args: &[String]) -> Result<u16> {
    let value = match args {
        [] => return Ok(DEFAULT_PORT),
        [value] => value.strip_prefix("--port=").unwrap_or(value),
        [option, value] if option == "--port" => value,
        _ => anyhow::bail!("Use dashboard [--port PORT]"),
    };
    let value = value.trim();
    if value.is_empty() {
        return Ok(0);
    }
    value.parse().context("Invalid port")
}

fn serve(root: PathBuf, assets: PathBuf, port: u16, label: &str) -> Result<()> {
    let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))?;
    let host = listener.local_addr()?.to_string();
    let origin = format!("http://{host}");
    let server = Arc::new(Server {
        root,
        assets,
        host,
        origin,
        board: Mutex::default(),
    });
    let (send, queue) = mpsc::sync_channel::<TcpStream>(PENDING_CONNECTIONS);
    let queue = Arc::new(Mutex::new(queue));
    for _ in 0..ACTIVE_CONNECTIONS {
        let queue = Arc::clone(&queue);
        let server = Arc::clone(&server);
        thread::Builder::new()
            .name("dashboard".into())
            .spawn(move || {
                loop {
                    let stream = match queue.lock() {
                        Ok(queue) => queue.recv(),
                        Err(_) => break,
                    };
                    match stream {
                        Ok(stream) => {
                            let _ = connection(&server, stream);
                        }
                        Err(_) => break,
                    }
                }
            })?;
    }
    println!("{label} {}", server.origin);
    io::stdout().flush()?;
    for stream in listener.incoming() {
        let stream = stream?;
        // Bound queued sockets and leave overload recovery to the client's refresh.
        let _ = send.try_send(stream);
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<()> {
    let root = env::current_dir()?;
    let assets = root.join(".agents/dashboard/dist");
    serve(root, assets, port(args)?, "BroccoliHarness •")
}

pub fn run_public(args: &[String], assets: &Path) -> Result<()> {
    serve(
        env::current_dir()?,
        assets.to_path_buf(),
        port(args)?,
        "Broccoli ·",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigning_and_closing_from_another_chat_retains_one_worker() {
        let mut stages = vec![json!({"name":"verify"})];
        let mut events = vec![
            json!({"agent":"review","stage":"verify","attempt":1,"current":true,"action":"work"}),
            json!({"agent":"review","stage":"verify","attempt":1,"current":true,"action":"finish","context":"abcdabcdabcdabcd","result":"Accepted"}),
        ];
        let (crew, execution) = stage_execution(&mut stages, &mut events);
        assert_eq!(crew.len(), 1);
        assert!(crew[0].get("chat").is_none());
        assert_eq!(crew[0]["result"], "Accepted");
        assert_eq!(execution, json!({"chats":1,"confirmed":0,"reported":1}));
        assert!(events[1].get("context").is_none());
    }

    #[test]
    fn timing_filters_bad_steps_and_includes_reused_evidence() {
        let event = json!({"action":"verify","verification":{
            "level":"focused","durationMs":200,"reason":"fixture",
            "steps":[{"name":"Artifacts","durationMs":0,"cpuMs":13,"cpuBudgetMs":10,"status":"reused","sourceEvidence":"run-example"},
                     {"name":"invalid","durationMs":-1,"status":"failed"}]
        }});
        let result = verification_timing(&event).expect("timing");
        assert_eq!(
            result["steps"],
            json!([{"name":"Artifacts","durationMs":0,"cpuMs":13,"cpuBudgetMs":10,"status":"reused","sourceEvidence":"run-example"}])
        );
    }
}
