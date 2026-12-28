use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{LazyLock, mpsc},
    thread,
    time::{Duration, Instant},
};

const STREAM_LIMIT: u64 = 8 * 1024 * 1024;
const RESULT_LIMIT: u64 = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(900);
const ENV_NAMES: &[&str] = &[
    "HOME",
    "USER",
    "PATH",
    "SHELL",
    "CODEX_HOME",
    "TMPDIR",
    "LANG",
    "SystemRoot",
    "USERPROFILE",
    "TEMP",
    "TMP",
];

fn schema() -> Value {
    let strings = json!({"type":"array","items":{"type":"string"}});
    json!({
        "type":"object",
        "properties":{
            "status":{"type":"string","enum":["ready","blocked","demo"]},
            "summary":{"type":"string"},
            "evidence":strings,
            "artifacts":strings,
        },
        "additionalProperties":false,
        "required":["status","summary","evidence","artifacts"]
    })
}

fn nonempty(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| !text.trim().is_empty() && !text.contains('\0'))
}

fn valid_stage_result(data: &Value) -> bool {
    data.as_object().is_some_and(|data| data.len() == 4)
        && matches!(data["status"].as_str(), Some("ready" | "blocked" | "demo"))
        && nonempty(&data["summary"])
        && data["evidence"]
            .as_array()
            .is_some_and(|items| items.iter().all(nonempty))
        && data["artifacts"].as_array().is_some_and(|items| {
            items.iter().all(|item| {
                nonempty(item)
                    && item.as_str().is_some_and(|file| {
                        !file
                            .chars()
                            .any(|ch| matches!(ch, '\\' | ':') || ch <= '\x1f')
                            && file.split('/').all(|part| !matches!(part, "" | "." | ".."))
                    })
            })
        })
}

fn stage_result(root: &Path) -> Result<Value> {
    let invalid = || anyhow::anyhow!("Missing or invalid Codex stage result");
    let path = root.join("result.json");
    let meta = fs::symlink_metadata(path).map_err(|_| invalid())?;
    ensure!(
        meta.is_file() && meta.len() <= RESULT_LIMIT,
        "Missing or invalid Codex stage result"
    );
    let bytes = crate::upgrade::local(root, "result.json")
        .map_err(|_| invalid())?
        .ok_or_else(invalid)?;
    ensure!(
        bytes.len() as u64 <= RESULT_LIMIT,
        "Missing or invalid Codex stage result"
    );
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    ensure!(
        valid_stage_result(&data),
        "Missing or invalid Codex stage result"
    );
    Ok(data)
}

fn model_name(model: &str) -> bool {
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i-u)^[a-z0-9][a-z0-9._:-]{0,95}$").expect("static expression")
    });
    MODEL.is_match(model) && !model.to_ascii_lowercase().starts_with("sk-")
}

fn stream_usage(mut source: impl BufRead) -> Result<Value> {
    let mut line = Vec::new();
    let mut counts = None;
    loop {
        line.clear();
        let size = source
            .by_ref()
            .take(STREAM_LIMIT + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| anyhow::anyhow!("Cannot read Codex events"))?;
        if size == 0 {
            break;
        }
        ensure!(size as u64 <= STREAM_LIMIT, "Codex event too large");
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let row: Value = serde_json::from_slice(&line)
            .map_err(|_| anyhow::anyhow!("Invalid or failed Codex event stream"))?;
        let kind = row["type"].as_str();
        ensure!(
            counts.is_none() && kind.is_some() && kind != Some("turn.failed"),
            "Invalid or failed Codex event stream"
        );
        if kind != Some("turn.completed") {
            continue;
        }
        let mut tokens = json!({});
        for (from, to) in [
            ("input_tokens", "inputTokens"),
            ("cached_input_tokens", "cachedInputTokens"),
            ("output_tokens", "outputTokens"),
        ] {
            if let Some(value) = row["usage"].get(from) {
                let number = value
                    .as_f64()
                    .filter(|n| *n >= 0.0 && *n < 9_007_199_254_740_992.0 && n.fract() == 0.0)
                    .context("Invalid or failed Codex event stream")?;
                tokens[to] = json!(number as u64);
            }
        }
        if let (Some(cached), Some(input)) = (
            tokens["cachedInputTokens"].as_u64(),
            tokens["inputTokens"].as_u64(),
        ) {
            ensure!(cached <= input, "Invalid or failed Codex event stream");
        }
        counts = Some(tokens);
    }
    counts.context("Codex stage did not complete")
}

#[cfg(unix)]
mod signals {
    use std::{
        io,
        sync::atomic::{AtomicBool, Ordering},
    };

    static INTERRUPTED: AtomicBool = AtomicBool::new(false);

    extern "C" fn stop(_: libc::c_int) {
        INTERRUPTED.store(true, Ordering::SeqCst);
    }

    pub(super) struct Interrupts(Vec<(libc::c_int, libc::sigaction)>);

    impl Interrupts {
        pub(super) fn install() -> io::Result<Self> {
            INTERRUPTED.store(false, Ordering::SeqCst);
            let mut guard = Self(Vec::new());
            // A zeroed sigaction is initialized before it is registered.
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = stop as *const () as libc::sighandler_t;
            // sigemptyset initializes the mask within our action.
            unsafe { libc::sigemptyset(&mut action.sa_mask) };
            for sig in [libc::SIGINT, libc::SIGTERM] {
                let mut previous = std::mem::MaybeUninit::<libc::sigaction>::uninit();
                // The OS fills previous when installing our handler.
                if unsafe { libc::sigaction(sig, &action, previous.as_mut_ptr()) } != 0 {
                    return Err(io::Error::last_os_error());
                }
                // A successful sigaction writes the old handler and mask.
                guard.0.push((sig, unsafe { previous.assume_init() }));
            }
            Ok(guard)
        }

        pub(super) fn interrupted(&self) -> bool {
            INTERRUPTED.load(Ordering::SeqCst)
        }
    }

    impl Drop for Interrupts {
        fn drop(&mut self) {
            for (sig, action) in &self.0 {
                // Restore the exact signal action registered by the caller.
                unsafe { libc::sigaction(*sig, action, std::ptr::null_mut()) };
            }
        }
    }
}

#[cfg(not(unix))]
mod signals {
    pub(super) struct Interrupts;
    impl Interrupts {
        pub(super) fn install() -> std::io::Result<Self> {
            Ok(Self)
        }
        pub(super) fn interrupted(&self) -> bool {
            false
        }
    }
}

struct Worker(Child, bool);

impl Drop for Worker {
    fn drop(&mut self) {
        if !self.1 {
            return;
        }
        #[cfg(unix)]
        if let Ok(group) = libc::pid_t::try_from(self.0.id()) {
            // The worker was spawned as leader of this private process group.
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
        #[cfg(not(unix))]
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

enum Capture {
    Input(io::Result<()>),
    Events(Result<Value>),
}

fn transport(mut command: Command, packet: Vec<u8>, time_limit: Duration) -> Result<Value> {
    let interrupt = signals::Interrupts::install()?;
    let started = Instant::now();
    let mut worker = Worker(
        command
            .spawn()
            .map_err(|_| anyhow::anyhow!("Cannot start Codex CLI"))?,
        true,
    );
    let mut stdin = worker
        .0
        .stdin
        .take()
        .context("Cannot send Codex stage packet")?;
    let stdout = worker.0.stdout.take().context("Cannot read Codex events")?;
    let (send, receive) = mpsc::channel();
    let sent = send.clone();
    thread::spawn(move || {
        let result = stdin.write_all(&packet);
        drop(stdin);
        let _ = sent.send(Capture::Input(result));
    });
    thread::spawn(move || {
        let _ = send.send(Capture::Events(stream_usage(BufReader::new(stdout))));
    });
    let mut input_done = false;
    let mut events = None;
    loop {
        ensure!(!interrupt.interrupted(), "Codex stage interrupted");
        ensure!(started.elapsed() < time_limit, "Codex stage timed out");
        let status = worker.0.try_wait().context("Cannot wait for Codex CLI")?;
        if input_done
            && events.is_some()
            && let Some(status) = status
        {
            ensure!(status.success(), "Codex stage did not complete");
            worker.1 = false;
            return events.context("Codex stage did not complete");
        }
        match receive.recv_timeout(Duration::from_millis(20)) {
            Ok(Capture::Input(result)) => {
                result.map_err(|_| anyhow::anyhow!("Cannot send Codex stage packet"))?;
                input_done = true;
            }
            Ok(Capture::Events(result)) => {
                events = Some(result?);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) if input_done && events.is_some() => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                anyhow::bail!("Codex stage did not complete")
            }
        }
    }
}

fn command(
    root: &Path,
    schema: &Path,
    output: &Path,
    write: bool,
    model: Option<&str>,
) -> Result<Command> {
    if let Some(model) = model {
        ensure!(model_name(model), "Invalid usage value");
    }
    let mut command = Command::new("codex");
    command
        .current_dir(root)
        .env_clear()
        .env("BROCCOLI_STAGE_WORKER", "1");
    for name in ENV_NAMES {
        if let Some(value) = env::var_os(name).filter(|value| !value.is_empty()) {
            command.env(name, value);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
        .args([
            "exec",
            "--ephemeral",
            "--json",
            "--sandbox",
            if write {
                "workspace-write"
            } else {
                "read-only"
            },
            "--output-schema",
        ])
        .arg(schema)
        .arg("-o")
        .arg(output);
    if let Some(model) = model {
        command.args(["--model", model]);
    }
    command
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok(command)
}

pub(super) fn execute(
    root: &Path,
    packet: &Value,
    write: bool,
    model: Option<&str>,
) -> Result<Value> {
    ensure!(packet.is_object(), "Invalid Codex stage options");
    let dir = tempfile::tempdir()?;
    let contract = dir.path().join("schema.json");
    let output = dir.path().join("result.json");
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    serde_json::to_writer(options.open(&contract)?, &schema())?;
    let cmd = command(root, &contract, &output, write, model)?;
    let started = Instant::now();
    let mut usage = transport(cmd, serde_json::to_vec(packet)?, TIMEOUT)?;
    usage["elapsedMs"] = json!(started.elapsed().as_millis());
    if let Some(model) = model {
        usage["model"] = json!(model);
    }
    let mut result = stage_result(dir.path())?;
    result["usage"] = usage;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_output_stays_out_of_usage_and_malformed_streams_fail() -> Result<()> {
        let usage = stream_usage(&b"{\"type\":\"event\",\"secret\":\"private\"}\n{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":8,\"cached_input_tokens\":4,\"output_tokens\":2}}\n"[..])?;
        assert_eq!(
            usage,
            json!({"inputTokens":8,"cachedInputTokens":4,"outputTokens":2})
        );
        for bad in [
            "{\"type\":\"turn.failed\"}\n",
            "{\"type\":\"turn.completed\"}\n{\"type\":\"late.event\"}",
            "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":2,\"cached_input_tokens\":3}}",
            "private body",
        ] {
            let error = stream_usage(bad.as_bytes()).unwrap_err().to_string();
            assert_eq!(error, "Invalid or failed Codex event stream");
        }
        Ok(())
    }

    #[test]
    fn command_uses_sanitized_environment_ephemeral_mode_and_read_only_scope() -> Result<()> {
        let cmd = command(
            Path::new("."),
            Path::new("schema.json"),
            Path::new("result.json"),
            false,
            Some("gpt-6.2-sol"),
        )?;
        assert_eq!(cmd.get_program(), "codex");
        let flags: Vec<_> = cmd.get_args().map(|arg| arg.to_string_lossy()).collect();
        assert!(
            flags
                .windows(2)
                .any(|pair| *pair == ["--sandbox", "read-only"])
        );
        assert!(flags.contains(&"--ephemeral".into()));
        assert!(
            cmd.get_envs()
                .all(|(name, _)| name == "BROCCOLI_STAGE_WORKER"
                    || ENV_NAMES.iter().any(|allowed| name == *allowed))
        );
        assert!(!model_name("sK-user-secret"));
        Ok(())
    }

    #[test]
    fn rejects_outside_paths_and_missing_evidence_keys() {
        for artifacts in [
            json!(["../notes.md"]),
            json!(["/private.md"]),
            json!(["a\\b.md"]),
        ] {
            assert!(!valid_stage_result(&json!({
                "status":"ready","summary":"Result","evidence":["Observed"],"artifacts":artifacts
            })));
        }
        assert!(!valid_stage_result(
            &json!({"status":"ready","summary":"Result","artifacts":[]})
        ));
    }
    #[cfg(unix)]
    #[test]
    fn mocked_transport_reads_only_usage_and_reaps_a_timed_out_worker() -> Result<()> {
        use std::os::unix::process::CommandExt;
        let shell = |script: &str| {
            let mut command = Command::new("/bin/sh");
            command
                .args(["-c", script])
                .process_group(0)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            command
        };
        let usage = transport(
            shell(
                r#"cat >/dev/null; printf '%s\n' '{"type":"turn.completed","usage":{"input_tokens":5}}'"#,
            ),
            b"fake packet".to_vec(),
            Duration::from_secs(2),
        )?;
        assert_eq!(usage, json!({"inputTokens": 5}));
        let start = Instant::now();
        let err = transport(
            shell("exec /bin/sleep 10"),
            Vec::new(),
            Duration::from_millis(60),
        )
        .expect_err("timeout");
        assert_eq!(err.to_string(), "Codex stage timed out");
        assert!(start.elapsed() < Duration::from_secs(2));
        Ok(())
    }
}
