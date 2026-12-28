use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs::{self, Metadata},
    io::{self, Read},
    path::Path,
    sync::LazyLock,
};

pub(crate) const FILE: &str = ".broccoli/adoption.json";
const MAX_BYTES: u64 = 64 * 1024;
const JS_MANAGERS: &[&str] = &["npm", "pnpm", "yarn", "bun"];

pub(crate) fn parse(mut profile: Value) -> Result<Value> {
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_:.-]{0,127}$").unwrap());
    let manager = profile["manager"].as_str().unwrap_or_default();
    ensure!(
        profile["version"].as_f64() == Some(1.0)
            && (JS_MANAGERS.contains(&manager) || matches!(manager, "python" | "cargo" | "none")),
        "Invalid {FILE}"
    );
    let checks = profile["checks"]
        .as_array()
        .filter(|checks| checks.len() <= 32)
        .with_context(|| format!("Invalid {FILE}"))?;
    let mut seen = HashSet::new();
    for check in checks {
        let args = check
            .as_array()
            .and_then(|args| args.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
            .context("Expected an adopted check command array")?;
        let valid = match (manager, args.as_slice()) {
            (manager, [tool, "run", script]) if JS_MANAGERS.contains(&manager) => {
                manager == *tool && SCRIPT.is_match(script)
            }
            ("python", ["python3", "-m", "pytest"])
            | ("python", ["python3", "-m", "unittest", "discover"])
            | ("python", ["python3", "-m", "unittest", "discover", "-s", "tests"])
            | ("cargo", ["cargo", "test"]) => true,
            _ => false,
        };
        ensure!(
            valid && seen.insert(args),
            "Invalid or duplicate adopted check for {manager}"
        );
    }
    let manager = manager.to_owned();
    Ok(json!({"version":1,"manager":manager,"checks":profile["checks"].take()}))
}

fn metadata(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn read(root: &Path) -> Result<Option<Value>> {
    let Some(folder) = metadata(&root.join(".broccoli"))? else {
        return Ok(None);
    };
    ensure!(folder.is_dir(), "Expected a local .broccoli directory");
    let path = root.join(FILE);
    let Some(meta) = metadata(&path)? else {
        return Ok(None);
    };
    ensure!(meta.is_file() && meta.len() <= MAX_BYTES, "Invalid {FILE}");
    let mut open = fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = open.open(&path)?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= MAX_BYTES,
        "Invalid {FILE}"
    );
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_BYTES, "Invalid {FILE}");
    let decoded = String::from_utf8_lossy(&bytes);
    Ok(Some(parse(serde_json::from_str(&decoded)?)?))
}

pub(crate) fn preserve(baseline: Option<&Value>, candidate: Option<&Value>) -> Result<()> {
    let Some(baseline) = baseline else {
        return Ok(());
    };
    let required = parse(baseline.clone())?;
    let candidate = candidate
        .map(|candidate| parse(candidate.clone()))
        .transpose()?;
    ensure!(
        candidate
            .as_ref()
            .is_some_and(|candidate| candidate["manager"] == required["manager"]
                && required["checks"]
                    .as_array()
                    .is_some_and(|required| candidate["checks"].as_array().is_some_and(
                        |checks| required.iter().all(|command| checks.contains(command))
                    ))),
        "The candidate removed or changed baseline adopted checks"
    );
    Ok(())
}

pub(crate) fn tool(profile: &Value) -> Option<&str> {
    match profile["manager"].as_str() {
        Some("none") | None => None,
        Some("python") => Some("python3"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn checks_can_be_added_or_reordered_but_never_dropped_or_replaced() {
        let base = parse(
            json!({"version":1,"manager":"npm","checks":[["npm","run","test"]],
            "untrusted_note":"must not be copied"}),
        )
        .unwrap();
        assert!(base.get("untrusted_note").is_none());
        let extra = parse(json!({"version":1,"manager":"npm","checks":[["npm","run","lint"],["npm","run","test"]]})).unwrap();
        assert!(preserve(Some(&base), Some(&extra)).is_ok());
        for altered in [
            json!({"version":1,"manager":"npm","checks":[["npm","run","lint"]]}),
            json!({"version":1,"manager":"pnpm","checks":[["pnpm","run","test"]]}),
        ] {
            assert_eq!(
                preserve(Some(&base), Some(&altered))
                    .unwrap_err()
                    .to_string(),
                "The candidate removed or changed baseline adopted checks"
            );
        }
        assert!(preserve(Some(&base), None).is_err());
        assert!(preserve(None, None).is_ok());
    }

    #[test]
    fn oversized_adoption_file_is_rejected() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join(".broccoli")).unwrap();
        assert!(read(root).unwrap().is_none());
        fs::write(root.join(FILE), vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(
            read(root)
                .unwrap_err()
                .to_string()
                .contains("Invalid .broccoli/adoption.json")
        );
    }

    #[cfg(unix)]
    #[test]
    fn redirected_adoption_file_is_rejected() {
        use std::os::unix::fs::symlink;
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join(".broccoli")).unwrap();
        fs::write(
            root.join("profile.json"),
            r#"{"version":1,"manager":"python","checks":[]}"#,
        )
        .unwrap();
        symlink("../profile.json", root.join(FILE)).unwrap();
        assert!(
            read(root)
                .unwrap_err()
                .to_string()
                .contains("Invalid .broccoli/adoption.json")
        );
    }
}
