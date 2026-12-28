use super::{git, required_git};
use crate::adopted::{self, FILE};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn candidate(cwd: &Path, state: &Value, base: Option<&str>) -> Result<Option<Value>> {
    let profile = adopted::read(cwd)?;
    adopted::preserve(
        state
            .get("adoptionBaseline")
            .filter(|profile| !profile.is_null()),
        profile.as_ref(),
    )?;
    let reference = base
        .filter(|base| regex!(r"^(?:[a-f0-9]{40}|[a-f0-9]{64})$").is_match(base))
        .unwrap_or("HEAD");
    let entry = git(cwd, &["ls-tree", reference, "--", FILE])?;
    if entry.status.success() && !entry.stdout.is_empty() {
        ensure!(
            entry.stdout.starts_with(b"100644 blob ") || entry.stdout.starts_with(b"100755 blob "),
            "Invalid baseline {FILE}"
        );
        let committed = required_git(cwd, &["show", &format!("{reference}:{FILE}")])?;
        let baseline = adopted::parse(serde_json::from_slice(&committed)?)?;
        adopted::preserve(Some(&baseline), profile.as_ref())?;
    }
    Ok(profile)
}

pub(super) fn install(
    cwd: &Path,
    profile: &Value,
    package: &Value,
) -> Result<Option<(String, Vec<String>)>> {
    let lock = |name: &str| cwd.join(name).try_exists();
    let command = match profile["manager"].as_str() {
        Some("npm") if lock("package-lock.json")? || lock("npm-shrinkwrap.json")? => {
            Some(("npm", vec!["ci", "--no-audit", "--no-fund"]))
        }
        Some("pnpm") if lock("pnpm-lock.yaml")? => {
            Some(("pnpm", vec!["install", "--frozen-lockfile"]))
        }
        Some("yarn") if lock("yarn.lock")? => {
            let classic = package["packageManager"]
                .as_str()
                .is_some_and(|manager| manager.starts_with("yarn@1."))
                || fs::read_to_string(cwd.join("yarn.lock"))?.starts_with("# yarn lockfile v1");
            Some((
                "yarn",
                vec![
                    "install",
                    if classic {
                        "--frozen-lockfile"
                    } else {
                        "--immutable"
                    },
                ],
            ))
        }
        Some("bun") if lock("bun.lock")? || lock("bun.lockb")? => {
            Some(("bun", vec!["install", "--frozen-lockfile"]))
        }
        _ => None,
    };
    Ok(command.map(|(tool, args)| {
        (
            tool.to_owned(),
            args.into_iter().map(str::to_owned).collect(),
        )
    }))
}

pub(super) fn required(profile: &Value) -> Result<Vec<String>> {
    let mut verified = adopted::parse(profile.clone())?;
    let checks: Vec<Vec<String>> = serde_json::from_value(verified["checks"].take())?;
    ensure!(!checks.is_empty(), "No native checks configured in {FILE}");
    checks
        .into_iter()
        .map(|command| {
            let executable = command
                .first()
                .context("Expected an adopted check command array")?;
            Ok(if executable == "cargo" {
                "Rust tests".into()
            } else {
                command.join(" ")
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    #[test]
    fn committed_and_task_baselines_both_require_their_checks() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        required_git(root, &["init", "-q"]).unwrap();
        fs::create_dir(root.join(".broccoli")).unwrap();
        let committed = json!({"version":1,"manager":"npm","checks":[["npm","run","test"]]});
        fs::write(root.join(FILE), committed.to_string()).unwrap();
        required_git(root, &["add", FILE]).unwrap();
        required_git(
            root,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-qm",
                "Initial",
                "--no-gpg-sign",
            ],
        )
        .unwrap();
        let base = String::from_utf8(required_git(root, &["rev-parse", "HEAD"]).unwrap()).unwrap();
        let state = json!({"adoptionBaseline":{"version":1,"manager":"npm","checks":[["npm","run","lint"]]}});
        let candidate_profile = json!({"version":1,"manager":"npm","checks":[["npm","run","test"],["npm","run","lint"]]});
        fs::write(root.join(FILE), candidate_profile.to_string()).unwrap();
        assert_eq!(
            candidate(root, &state, Some(base.trim())).unwrap(),
            Some(candidate_profile)
        );

        for check in ["test", "lint"] {
            fs::write(
                root.join(FILE),
                json!({"version":1,"manager":"npm","checks":[["npm","run",check]]}).to_string(),
            )
            .unwrap();
            assert_eq!(
                candidate(root, &state, Some(base.trim()))
                    .unwrap_err()
                    .to_string(),
                "The candidate removed or changed baseline adopted checks"
            );
        }
    }

    #[test]
    fn frozen_install_uses_the_adopted_manager_and_matching_lockfile() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let profile = json!({"manager":"yarn"});
        assert!(install(root, &profile, &Value::Null).unwrap().is_none());
        fs::write(root.join("yarn.lock"), "# yarn lockfile v1\n").unwrap();
        fs::write(root.join("package-lock.json"), "{}").unwrap();
        let classic = install(root, &profile, &Value::Null).unwrap().unwrap();
        assert_eq!(
            classic,
            (
                "yarn".into(),
                vec!["install".into(), "--frozen-lockfile".into()]
            )
        );
        fs::write(root.join("yarn.lock"), "__metadata:\n").unwrap();
        let modern = install(root, &profile, &json!({"packageManager":"yarn@4.0.0"}))
            .unwrap()
            .unwrap();
        assert_eq!(
            modern,
            ("yarn".into(), vec!["install".into(), "--immutable".into()])
        );
        assert!(
            install(root, &json!({"manager":"python"}), &Value::Null)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn adopted_checks_require_explicit_reporter_step_names() {
        assert_eq!(
            required(&json!({"version":1,"manager":"cargo","checks":[["cargo","test"]]})).unwrap(),
            ["Rust tests"]
        );
        assert_eq!(
            required(&json!({"version":1,"manager":"python","checks":[["python3","-m","unittest","discover"]]})).unwrap(),
            ["python3 -m unittest discover"]
        );
        assert!(required(&json!({"version":1,"manager":"none","checks":[]})).is_err());
    }
}
