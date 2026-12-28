use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, BufRead},
    process::{Command, Stdio},
};

fn translate(id: &str, row: &Value) -> Result<Value> {
    ensure!(row["change"] == id, "Wrong task in client stream");
    let kind = row["hook_event_name"]
        .as_str()
        .or_else(|| row["type"].as_str());
    let action = match kind {
        Some("SubagentStart") => "work",
        Some("SubagentCompleted") => "finish",
        Some("SubagentCancelled") => "cancel",
        Some("TaskBlocked") => "block",
        Some("StageSatisfied") => "pass",
        _ => anyhow::bail!("Unsupported client event"),
    };
    if matches!(action, "work" | "finish" | "cancel") {
        ensure!(
            row["agent_id"]
                .as_str()
                .is_some_and(|v| !v.is_empty() && v != "lead"),
            "Expected a specialist ID"
        );
    }
    ensure!(
        action != "pass" || row["agent_id"] == "lead",
        "Stage satisfaction requires lead approval"
    );
    let mut event = json!({"action":action});
    for (key, name) in [
        ("event_id", "id"),
        ("stage", "stage"),
        ("attempt", "attempt"),
        ("revision", "revision"),
        ("agent_id", "agent"),
        ("result", "result"),
        ("usage", "usage"),
    ] {
        if let Some(value) = row.get(key) {
            event[name] = value.clone();
        }
    }
    if let Some(usage) = event.get("usage") {
        crate::report::usage_valid(usage)?;
    }
    if let Some(kind) = row.get("agent_type") {
        let name = kind.as_str().context("Expected an agent type")?;
        event["role"] = json!(name.strip_prefix("broccoli_").unwrap_or(name));
    }
    if matches!(action, "finish" | "cancel")
        && let Some(launch) = row.get("launch_id")
    {
        event["launchId"] = launch.clone();
    }
    if action == "work" && event["result"].is_null() {
        event["result"] = json!("Subagent launched");
    }
    Ok(event)
}

#[cfg(unix)]
fn recover(id: &str, pid: &str) -> Result<()> {
    ensure!(
        regex::Regex::new("^[1-9][0-9]{0,8}$")?.is_match(pid),
        "Expected the recorded local writer PID"
    );
    ensure!(
        fs::symlink_metadata(".work")?.is_dir(),
        "Expected a local .work directory"
    );
    let path = format!(".work/{id}.writer");
    let guard = format!("{path}.recovery");
    fs::create_dir(&guard)?;
    let result = (|| -> Result<()> {
        ensure!(
            fs::symlink_metadata(&path)?.is_file() && fs::read_to_string(&path)? == pid,
            "Writer changed"
        );
        // Signal zero probes liveness without sending a signal.
        let status = unsafe { libc::kill(pid.parse()?, 0) };
        ensure!(status != 0, "Writer PID is still active");
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error.into());
        }
        fs::remove_file(&path)?;
        Ok(())
    })();
    fs::remove_dir(&guard)?;
    result
}

pub fn run(args: &[String]) -> Result<()> {
    let id = args.get(1).context("Expected a task slug")?;
    ensure!(
        regex::Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(id),
        "Expected a task slug"
    );
    match args {
        [cmd, _] if cmd == "stream" => {
            for (offset, line) in io::stdin().lock().lines().enumerate() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let row = serde_json::from_str(&line)
                    .with_context(|| format!("Invalid client JSON on line {}", offset + 1))?;
                let event = translate(id, &row)?;
                let status = Command::new(env::current_exe()?)
                    .args(["workflow", "event", id, &event.to_string()])
                    .stdin(Stdio::null())
                    .status()?;
                ensure!(
                    status.success(),
                    "Client stream stopped on line {}",
                    offset + 1
                );
            }
            Ok(())
        }
        #[cfg(unix)]
        [cmd, _, pid] if cmd == "recover" => recover(id, pid),
        _ => anyhow::bail!("Expected stream ID or recover ID PID"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_only_public_event_fields() {
        let event=translate("sample",&json!({"change":"sample","type":"SubagentStart","agent_id":"worker","agent_type":"broccoli_qa","prompt":"private","tool_input":"never forward"})).unwrap();
        assert_eq!(
            event,
            json!({"action":"work","role":"qa","agent":"worker","result":"Subagent launched"})
        );
        assert!(
            translate(
                "sample",
                &json!({"change":"sample","type":"StageSatisfied","agent_id":"worker"})
            )
            .is_err()
        );
    }
}
