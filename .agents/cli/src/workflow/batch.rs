use super::*;
use crate::verification::Batch;
pub(super) fn run(args: &[String]) -> Result<bool> {
    ensure!(args.len() == 2, "workflow batch JSON");
    let entries: Vec<V> = serde_json::from_str(&args[1])?;
    ensure!(
        (2..=32).contains(&entries.len()),
        "Expected 2–32 batch entries"
    );
    let mut ids = Vec::new();
    let valid = regex::Regex::new(r"^[a-z][a-z0-9-]{0,62}$")?;
    let root = std::env::current_dir()?;
    for entry in &entries {
        let id = entry["id"]
            .as_str()
            .filter(|v| valid.is_match(v))
            .context("Expected distinct task IDs")?;
        ensure!(!ids.iter().any(|v| v == id), "Expected distinct task IDs");
        ids.push(id.to_owned());
        let (_, s) = roadmap::load_task(&root, id)?;
        ensure!(
            s["worktree"].is_null()
                && s["stage"] == "verify"
                && entry["note"].as_str().is_some_and(|v| !v.trim().is_empty()),
            "Integrate {id} into this checkout at verify before batch acceptance"
        );
        if !crate::verification::supports(&s, &root)? {
            return Ok(false);
        }
    }
    let batch = Batch::new(ids)?;
    let mut failed = false;
    for (entry, id) in entries.iter().zip(&batch.ids) {
        let mut command = vec![
            "verify".into(),
            id.clone(),
            entry["note"].as_str().context("Missing note")?.to_owned(),
        ];
        if !entry["ds"].is_null() {
            command.extend(["--ds".into(), entry["ds"].to_string()]);
        }
        command.push("--full".into());
        let result = stages::transition(&command, None, Some(&batch)).and_then(|ok| {
            ensure!(ok, "Batch candidate or verification requirements changed");
            Ok(())
        });
        if let Err(e) = result {
            failed = true;
            eprintln!("{id} blocked: {e:#}");
        }
    }
    ensure!(!failed, "Batch verification failed");
    Ok(true)
}

pub(super) fn peer_delivery(state: &V, verified: &V, root: &Path) -> Result<bool> {
    let batch = &verified["batch"];
    if batch["key"].as_str().is_none_or(str::is_empty)
        || batch["content"] != revision::without_roadmap(root)?
    {
        return Ok(false);
    }
    let mut links = std::collections::HashMap::new();
    for name in list(&state["batchIds"]) {
        let id = name.as_str().context("Invalid batch ID")?;
        let (_, peer) = roadmap::load_task(Path::new("."), id)?;
        if let Some(row) = list(&peer["history"]).last()
            && peer["status"] == "done"
            && row["action"] == "pass"
            && row["stage"] == "deliver"
            && row["batchMove"]["key"] == batch["key"]
        {
            links.insert(
                row["batchMove"]["before"]
                    .as_str()
                    .context("Invalid batch movement")?
                    .to_owned(),
                row["batchMove"]["after"]
                    .as_str()
                    .context("Invalid batch movement")?
                    .to_owned(),
            );
        }
    }
    let current = roadmap::current_digest()?;
    let mut digest = batch["roadmap"].as_str().context("Missing batch roadmap")?;
    for _ in 0..links.len() {
        let Some(next) = links.get(digest) else {
            return Ok(false);
        };
        if next == &current {
            return Ok(true);
        }
        digest = next;
    }
    Ok(false)
}
