use anyhow::{Context, Result, anyhow, bail, ensure};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    env,
    ffi::{OsStr, OsString},
    io::{self, BufRead, BufReader, Read as _, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        LazyLock,
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

const OVERRIDES: &[&str] = &[
    "features.apps=false",
    "features.plugins=false",
    "features.hooks=false",
    "features.multi_agent=false",
    "features.memories=false",
    "features.skill_mcp_dependency_install=false",
    "web_search=\"disabled\"",
    "sandbox_workspace_write.network_access=false",
    "sandbox_workspace_write.exclude_slash_tmp=true",
    "sandbox_workspace_write.exclude_tmpdir_env_var=true",
    "sandbox_workspace_write.writable_roots=[]",
    "shell_environment_policy.ignore_default_excludes=false",
];
const TOKEN_USAGE: &str = "thread/tokenUsage/updated";
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
const STOP_LIMIT: Duration = Duration::from_secs(5);
const EXIT_GRACE: Duration = Duration::from_secs(3);
const POLL_INTERVAL: Duration = Duration::from_millis(20);
const MAX_FRAME: u64 = 8 * 1024 * 1024;

pub(super) enum Request {
    Stop,
    Send(String, Sender<Result<()>>),
}

pub(super) struct Handle(Sender<Request>);

impl Handle {
    pub(super) fn from_sender(sender: Sender<Request>) -> Self {
        Self(sender)
    }

    pub(super) fn send(&self, text: &str, receipt: Sender<Result<()>>) -> Result<()> {
        input(text)?;
        self.0
            .send(Request::Send(text.to_owned(), receipt))
            .map_err(|_| anyhow!("No active Codex turn."))
    }

    pub(super) fn stop(&self) -> Result<()> {
        // Dropping the receiver means the run already stopped issuing work.
        let _ = self.0.send(Request::Stop);
        Ok(())
    }
}

fn input(text: &str) -> Result<Value> {
    ensure!(!text.trim().is_empty(), "Expected nonempty Codex input.");
    Ok(json!([{ "type": "text", "text": text, "text_elements": [] }]))
}

fn policy(session: &Value, cwd: &Path, read_only: bool) -> Result<()> {
    let sandbox = &session["sandbox"];
    let directory_matches = session["cwd"]
        .as_str()
        .and_then(|path| std::fs::canonicalize(path).ok())
        .is_some_and(|path| path == cwd);
    let expected = if read_only {
        "readOnly"
    } else {
        "workspaceWrite"
    };
    ensure!(
        session["approvalPolicy"] == "never"
            && directory_matches
            && sandbox["type"] == expected
            && sandbox["networkAccess"] == false
            && (read_only
                || (sandbox["writableRoots"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
                    && sandbox["excludeSlashTmp"] == true
                    && sandbox["excludeTmpdirEnvVar"] == true)),
        "Codex did not confirm the requested sandbox."
    );
    Ok(())
}

fn launch_command(executable: &OsStr, cwd: &Path) -> Command {
    let mut child = Command::new(executable);
    child.current_dir(cwd).args(["app-server", "--stdio"]);
    for item in OVERRIDES {
        child.args(["-c", item]);
    }
    for name in [
        "CODEX_MCP_PARENT_BINDING",
        "CODEX_MCP_PARENT_PID",
        "CODEX_APP_TOOLS_PIPE_PATH",
        "CODEX_THREAD_ID",
        "CODEX_SESSION_ID",
        "CODEX_TOOL_CALL_ID",
    ] {
        child.env_remove(name);
    }
    child
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    child
}

pub(super) fn launch(
    cwd: &Path,
    prompt: &str,
    read_only: bool,
    thread_id: Option<&str>,
    events: Sender<Value>,
) -> Result<Handle> {
    let executable = env::var_os("CODEX_APP_RUNTIME_CLI_PATH")
        .filter(|path| Path::new(path).is_absolute())
        .unwrap_or_else(|| OsString::from("codex"));
    launch_turn(&executable, cwd, prompt, read_only, thread_id, events)
}

enum Wire {
    Frame(Value),
    Failure(&'static str),
}

fn frames(stdout: ChildStdout, output: &Sender<Wire>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        let size = match reader
            .by_ref()
            .take(MAX_FRAME + 1)
            .read_until(b'\n', &mut line)
        {
            Ok(0) => break,
            Ok(size) => size,
            Err(_) => {
                let _ = output.send(Wire::Failure("Codex output stream closed."));
                return;
            }
        };
        let Ok(frame) = serde_json::from_slice::<Value>(&line) else {
            let _ = output.send(Wire::Failure("Invalid Codex app-server response."));
            return;
        };
        if size as u64 > MAX_FRAME || !frame.is_object() {
            let _ = output.send(Wire::Failure("Invalid Codex app-server response."));
            return;
        }
        if output.send(Wire::Frame(frame)).is_err() {
            return;
        }
    }
    let _ = output.send(Wire::Failure(
        "Codex disconnected before confirming the result.",
    ));
}

struct Process {
    child: Child,
    input: Option<Sender<Value>>,
    reaped: bool,
}

impl Process {
    fn launch(executable: &OsStr, cwd: &Path) -> Result<(Self, Receiver<Wire>)> {
        let child = launch_command(executable, cwd)
            .spawn()
            .context("Unable to start Codex. Check the CLI installation and sign-in.")?;
        let mut process = Self {
            child,
            input: None,
            reaped: false,
        };
        let mut stdin = process
            .child
            .stdin
            .take()
            .context("Codex input stream unavailable.")?;
        let stdout = process
            .child
            .stdout
            .take()
            .context("Codex output stream unavailable.")?;
        let (frames_tx, frames_rx) = mpsc::channel();
        let failures = frames_tx.clone();
        let (input, requests) = mpsc::channel::<Value>();
        thread::Builder::new()
            .name("workspace-codex-read".into())
            .spawn(move || frames(stdout, &frames_tx))?;
        thread::Builder::new()
            .name("workspace-codex-write".into())
            .spawn(move || {
                for frame in requests {
                    if serde_json::to_writer(&mut stdin, &frame).is_err()
                        || stdin.write_all(b"\n").is_err()
                    {
                        let _ = failures.send(Wire::Failure("Codex input stream closed."));
                        break;
                    }
                }
            })?;
        process.input = Some(input);
        Ok((process, frames_rx))
    }

    fn send(&self, frame: Value) -> Result<()> {
        self.input
            .as_ref()
            .context("Codex turn ended.")?
            .send(frame)
            .map_err(|_| anyhow!("Codex input stream closed."))
    }

    fn kill_group(&self) -> Result<()> {
        let group = libc::pid_t::try_from(self.child.id())?;
        // The child was spawned as leader of a private process group.
        if unsafe { libc::killpg(group, libc::SIGKILL) } == -1 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error).context("Unable to confirm Codex stopped.");
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        self.input.take();
        let until = Instant::now() + EXIT_GRACE;
        loop {
            if self.child.try_wait()?.is_some() {
                self.reaped = true;
                // A detached Codex process must not leave workers in its group.
                return self.kill_group();
            }
            if Instant::now() >= until {
                self.kill_group()?;
                self.child.wait()?;
                self.reaped = true;
                return Ok(());
            }
            thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !self.reaped && self.kill_group().is_ok() {
            let _ = self.child.wait();
        }
    }
}

fn launch_turn(
    executable: &OsStr,
    cwd: &Path,
    prompt: &str,
    read_only: bool,
    thread_id: Option<&str>,
    events: Sender<Value>,
) -> Result<Handle> {
    let initial = input(prompt)?;
    let cwd = cwd.canonicalize()?;
    let (process, frames) = Process::launch(executable, &cwd)?;
    let (sender, requests) = mpsc::channel();
    let mut turn = Turn::new(process, frames, requests, events, thread_id);
    thread::Builder::new()
        .name("workspace-codex-turn".into())
        .spawn(move || turn.run(&cwd, initial, read_only))?;
    Ok(Handle::from_sender(sender))
}

struct Steering {
    receipt: Sender<Result<()>>,
    deadline: Instant,
}

struct Turn {
    process: Process,
    frames: Receiver<Wire>,
    requests: Receiver<Request>,
    events: Sender<Value>,
    sequence: u64,
    thread_id: Option<String>,
    turn_id: Option<String>,
    fresh: bool,
    stopping: Option<(u64, Instant)>,
    early: Vec<(String, Value)>,
    steering: HashMap<u64, Steering>,
    usage: Value,
}

impl Turn {
    fn new(
        process: Process,
        frames: Receiver<Wire>,
        requests: Receiver<Request>,
        events: Sender<Value>,
        thread_id: Option<&str>,
    ) -> Self {
        Self {
            process,
            frames,
            requests,
            events,
            sequence: 0,
            thread_id: thread_id.map(str::to_owned),
            turn_id: None,
            fresh: thread_id.is_none(),
            stopping: None,
            early: Vec::new(),
            steering: HashMap::new(),
            usage: json!({"model":null,"inputTokens":null,"cachedInputTokens":null,"outputTokens":null,"elapsedMs":null}),
        }
    }

    fn event(&self, kind: &str, text: &Value) {
        if text.as_str().is_some_and(|text| !text.is_empty()) {
            let _ = self.events.send(json!({"type": kind, "text": text}));
        }
    }

    fn send_rpc(&mut self, method: &str, params: Value) -> Result<u64> {
        self.sequence += 1;
        self.process
            .send(json!({"id":self.sequence, "method":method, "params":params}))?;
        Ok(self.sequence)
    }

    fn answer_request(&self, frame: &Value, method: &str) -> Result<()> {
        let params = &frame["params"];
        if method == "item/tool/requestUserInput"
            && self.thread_id.as_deref() == params["threadId"].as_str()
            && self.thread_id.is_some()
            && let Some(questions) = params["questions"].as_array()
        {
            for question in questions {
                self.event("question", &question["question"]);
            }
        }
        self.process.send(json!({
            "id": frame["id"],
            "error": {"code": -32601, "message": "Interactive requests unavailable."}
        }))
    }

    fn next_frame(&self) -> Result<Option<Value>> {
        match self.frames.recv_timeout(POLL_INTERVAL) {
            Ok(Wire::Frame(frame)) => Ok(Some(frame)),
            Ok(Wire::Failure(reason)) => bail!("{reason}"),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => {
                bail!("Codex disconnected before confirming the result.")
            }
        }
    }

    fn result(frame: &Value, method: &str) -> Result<Value> {
        if !frame["error"].is_null() {
            let code = frame["error"]["code"].as_i64().unwrap_or_default();
            bail!("Codex rejected {method} ({code}).");
        }
        Ok(frame["result"].clone())
    }

    fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.send_rpc(method, params)?;
        let deadline = Instant::now() + REQUEST_LIMIT;
        while Instant::now() < deadline {
            match self.requests.try_recv() {
                Ok(Request::Stop) | Err(TryRecvError::Disconnected) => {
                    bail!("Codex startup cancelled.")
                }
                Ok(Request::Send(_, receipt)) => {
                    let _ = receipt.send(Err(anyhow!("No active Codex turn.")));
                }
                Err(TryRecvError::Empty) => {}
            }
            let Some(frame) = self.next_frame()? else {
                continue;
            };
            if let Some(method) = frame["method"].as_str() {
                if frame.get("id").is_some() {
                    self.answer_request(&frame, method)?;
                } else if matches!(method, "turn/completed" | "item/completed" | TOKEN_USAGE) {
                    ensure!(self.early.len() < 2048, "Too many early Codex messages.");
                    self.early
                        .push((method.to_owned(), frame["params"].clone()));
                }
            } else if frame["id"] == id {
                return Self::result(&frame, method);
            }
        }
        bail!("Codex {method} timed out. Delivery unknown.")
    }

    fn begin(&mut self, cwd: &Path, initial: Value, read_only: bool) -> Result<()> {
        self.rpc(
            "initialize",
            json!({"clientInfo":{"name":"broccoli_workspace","version":"1.0.0"}}),
        )?;
        self.process.send(json!({"method":"initialized"}))?;
        let configured = self.rpc("config/read", json!({"cwd":cwd}))?;
        let disabled: Map<String, Value> = configured["config"]["mcp_servers"]
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .map(|key| (key.clone(), json!({"enabled": false})))
            .collect();
        let mut params = json!({
            "cwd": cwd,
            "approvalPolicy": "never",
            "sandbox": if read_only {"read-only"} else {"workspace-write"},
            "config": {"mcp_servers":disabled},
        });
        let method = if let Some(thread_id) = &self.thread_id {
            params["threadId"] = json!(thread_id);
            "thread/resume"
        } else {
            "thread/start"
        };
        if let Ok(model) = env::var("BROCCOLI_CODEX_MODEL")
            && !model.is_empty()
        {
            params["model"] = json!(model);
        }
        let session = self.rpc(method, params)?;
        policy(&session, cwd, read_only)?;
        let thread_id = session["thread"]["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .context("Unexpected Codex thread.")?;
        ensure!(
            self.thread_id.as_deref().is_none_or(|id| id == thread_id),
            "Unexpected Codex thread."
        );
        self.thread_id = Some(thread_id.to_owned());
        static MODEL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^[a-z0-9][a-z0-9._:-]{0,95}$").unwrap());
        self.usage["model"] = json!(session["model"].as_str().filter(|model| {
            !model.to_ascii_lowercase().starts_with("sk-") && MODEL.is_match(model)
        }));
        let start = self.rpc(
            "turn/start",
            json!({
                "threadId": self.thread_id, "input": initial, "approvalPolicy": "never",
                "sandboxPolicy": session["sandbox"],
            }),
        )?;
        self.turn_id = Some(
            start["turn"]["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .context("Missing Codex turn ID.")?
                .to_owned(),
        );
        let _ = self.events.send(
            json!({"type":"start", "threadId":self.thread_id, "pid":self.process.child.id()}),
        );
        Ok(())
    }

    fn notify(&mut self, method: &str, params: &Value) -> Result<bool> {
        if self.thread_id.as_deref() != params["threadId"].as_str() {
            return Ok(false);
        }
        let same_turn = self.turn_id.as_deref() == params["turnId"].as_str();
        if method == "turn/completed" && self.turn_id.as_deref() == params["turn"]["id"].as_str() {
            let turn = &params["turn"];
            self.usage["elapsedMs"] = count(&turn["durationMs"]);
            if self.stopping.is_some() || turn["status"] == "interrupted" {
                bail!("Codex turn interrupted.");
            }
            ensure!(
                turn["status"] == "completed",
                "Codex turn failed. Check sign-in, model availability, connectivity and usage limits."
            );
            return Ok(true);
        }
        if method == TOKEN_USAGE && self.fresh && same_turn {
            let total = &params["tokenUsage"]["total"];
            self.usage["inputTokens"] = count(&total["inputTokens"]);
            self.usage["cachedInputTokens"] = count(&total["cachedInputTokens"]);
            if let (Some(input), Some(cached)) = (
                self.usage["inputTokens"].as_u64(),
                self.usage["cachedInputTokens"].as_u64(),
            ) && cached > input
            {
                self.usage["cachedInputTokens"] = Value::Null;
            }
            self.usage["outputTokens"] = count(&total["outputTokens"]);
        }
        if method == "item/completed" && same_turn && params["item"]["type"] == "agentMessage" {
            let item = &params["item"];
            self.event(
                if item["phase"] == "commentary" {
                    "progress"
                } else {
                    "reply"
                },
                &item["text"],
            );
            for question in item["questions"].as_array().into_iter().flatten() {
                self.event("question", &question["title"]);
            }
        }
        Ok(false)
    }

    fn interrupt(&mut self) -> Result<()> {
        if self.stopping.is_none() {
            let id = self
                .send_rpc(
                    "turn/interrupt",
                    json!({
                        "threadId":self.thread_id, "turnId":self.turn_id
                    }),
                )
                .context("Codex interrupt failed.")?;
            self.stopping = Some((id, Instant::now() + STOP_LIMIT));
        }
        Ok(())
    }

    fn request(&mut self, request: Request) -> Result<()> {
        match request {
            Request::Stop => self.interrupt(),
            Request::Send(text, receipt) => {
                if self.stopping.is_some() {
                    let _ = receipt.send(Err(anyhow!("No active Codex turn.")));
                    return Ok(());
                }
                let id = self.send_rpc("turn/steer", json!({
                    "threadId":self.thread_id, "expectedTurnId":self.turn_id, "input":input(&text)?
                }));
                match id {
                    Ok(id) => {
                        self.steering.insert(
                            id,
                            Steering {
                                receipt,
                                deadline: Instant::now() + REQUEST_LIMIT,
                            },
                        );
                    }
                    Err(error) => {
                        let _ = receipt.send(Err(error));
                    }
                }
                Ok(())
            }
        }
    }

    fn active(&mut self) -> Result<()> {
        for (method, params) in std::mem::take(&mut self.early) {
            if self.notify(&method, &params)? {
                return Ok(());
            }
        }
        let limit = Instant::now() + Duration::from_secs(30 * 60);
        loop {
            match self.requests.try_recv() {
                Ok(request) => self.request(request)?,
                Err(TryRecvError::Disconnected) => self.interrupt()?,
                Err(TryRecvError::Empty) => {}
            }
            let now = Instant::now();
            if now >= limit {
                self.interrupt()?;
            }
            ensure!(
                self.stopping.is_none_or(|(_, deadline)| now < deadline),
                "Codex interrupt timed out."
            );
            self.steering.retain(|_, request| {
                if now >= request.deadline {
                    let _ = request.receipt.send(Err(anyhow!(
                        "Codex turn/steer timed out. Delivery unknown."
                    )));
                    false
                } else {
                    true
                }
            });
            let Some(frame) = self.next_frame()? else {
                continue;
            };
            if let Some(method) = frame["method"].as_str() {
                if frame.get("id").is_some() {
                    self.answer_request(&frame, method)?;
                } else if self.notify(method, &frame["params"])? {
                    return Ok(());
                }
            } else if let Some(id) = frame["id"].as_u64() {
                if let Some(request) = self.steering.remove(&id) {
                    let response = Self::result(&frame, "turn/steer").and_then(|response| {
                        ensure!(
                            self.turn_id.as_deref() == response["turnId"].as_str(),
                            "Codex returned a different turn ID."
                        );
                        Ok(())
                    });
                    let _ = request.receipt.send(response);
                } else if self.stopping.is_some_and(|(pending, _)| pending == id) {
                    Self::result(&frame, "turn/interrupt").context("Codex interrupt failed.")?;
                }
            }
        }
    }

    fn run(&mut self, cwd: &Path, initial: Value, read_only: bool) {
        let result = self
            .begin(cwd, initial, read_only)
            .and_then(|()| self.active());
        for request in self.steering.drain().map(|(_, request)| request) {
            let _ = request.receipt.send(Err(anyhow!("Codex turn ended.")));
        }
        let exit = self.process.finish();
        let done = match exit.and(result) {
            Ok(()) => json!({"type":"done", "ok":true, "usage":self.usage}),
            Err(error) => {
                let error = error.to_string();
                self.event("error", &json!(error));
                json!({
                    "type":"done", "ok":false, "error":error, "usage":self.usage,
                    "started":self.turn_id.is_some()
                })
            }
        };
        let _ = self.events.send(done);
    }
}

fn count(value: &Value) -> Value {
    let safe = value
        .as_f64()
        .filter(|n| (0.0..=9_007_199_254_740_991.0).contains(n) && n.fract() == 0.0);
    json!(safe.map(|n| n as u64))
}

#[cfg(test)]
mod tests;
