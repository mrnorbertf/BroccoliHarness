use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};

pub struct Journal(Connection);

// Match JSON.stringify(body, Object.keys(body).sort()) for existing browser requests.
fn signature(body: &Value) -> Result<String> {
    let mut keys: Vec<_> = body
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Expected an action"))?
        .keys()
        .collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    fn canonical(v: &Value, keys: &[&String]) -> Value {
        match v {
            Value::Object(m) => Value::Object(
                keys.iter()
                    .filter_map(|k| m.get(*k).map(|x| ((*k).clone(), canonical(x, keys))))
                    .collect(),
            ),
            Value::Array(a) => Value::Array(a.iter().map(|x| canonical(x, keys)).collect()),
            _ => v.clone(),
        }
    }
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&canonical(body, &keys))?)
    ))
}

impl Journal {
    pub fn open(dir: &Path) -> Result<Self> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(dir)?;
        let path = dir.join("workspace.sqlite");
        ensure!(!path.is_symlink(), "Unexpected journal link");
        let db = Connection::open(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        }
        db.busy_timeout(Duration::ZERO)?;
        db.execute_batch(
            "PRAGMA locking_mode=EXCLUSIVE;
 BEGIN EXCLUSIVE;
 CREATE TABLE IF NOT EXISTS session (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS requests (id TEXT PRIMARY KEY, signature TEXT NOT NULL, outcome TEXT);
 COMMIT;",
        )?;
        Ok(Self(db))
    }
    pub fn load(&self) -> Result<Value> {
        let raw: Option<String> = self
            .0
            .query_row("SELECT data FROM session WHERE id=1", [], |r| r.get(0))
            .optional()?;
        match raw {
            Some(s) => Ok(serde_json::from_str(&s)?),
            None => Ok(json!({"cards":{},"queue":[],"limit":1,"paused":false})),
        }
    }
    pub fn save(&self, state: &Value) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO session VALUES(1,?)",
            [state.to_string()],
        )?;
        Ok(())
    }
    pub fn intent(&self, body: &Value) -> Result<Option<Value>> {
        let id = body["requestId"].as_str().unwrap_or_default();
        ensure!(
            (8..=100).contains(&id.len())
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
            "Expected a request ID"
        );
        let sig = signature(body)?;
        let old: Option<(String, Option<String>)> = self
            .0
            .query_row(
                "SELECT signature,outcome FROM requests WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((previous, outcome)) = old {
            ensure!(
                previous == sig,
                "Request ID is already bound to another action."
            );
            let raw = outcome.ok_or_else(|| {
                anyhow::anyhow!(
                    "Interrupted action. Refresh and inspect the current task before retrying."
                )
            })?;
            return Ok(Some(serde_json::from_str(&raw)?));
        }
        self.0
            .execute("INSERT INTO requests VALUES(?,?,NULL)", params![id, sig])?;
        Ok(None)
    }
    pub fn finish(&mut self, id: &str, state: &Value, outcome: &Value) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO session VALUES(1,?)",
            [state.to_string()],
        )?;
        ensure!(
            tx.execute(
                "UPDATE requests SET outcome=? WHERE id=? AND outcome IS NULL",
                params![outcome.to_string(), id]
            )? == 1,
            "Missing pending request"
        );
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_replays_committed_intents_and_rejects_ambiguous_writes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let open = || Journal::open(tmp.path());
        let mut j = open()?;
        assert!(open().is_err());
        let action = json!({"requestId":"action-01","ids":["demo"],"action":"start"});
        let outcome = json!({"ok":true});
        let state = json!({"queue":["demo"]});
        assert!(j.intent(&action)?.is_none());
        j.finish("action-01", &state, &outcome)?;
        let pending = json!({"requestId":"action-02"});
        j.intent(&pending)?;
        assert!(j.finish("missing", &json!({}), &outcome).is_err());
        drop(j);
        let j = open()?;
        assert_eq!(j.load()?, state);
        assert_eq!(
            j.intent(&json!({"action":"start","ids":["demo"],"requestId":"action-01"}))?,
            Some(outcome)
        );
        assert!(
            j.intent(&json!({"requestId":"action-01","action":"stop"}))
                .is_err()
        );
        assert!(
            j.intent(&pending)
                .unwrap_err()
                .to_string()
                .contains("Interrupted")
        );
        Ok(())
    }
}
