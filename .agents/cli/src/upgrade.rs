use crate::{generator, roadmap};
use anyhow::{Context, Result, anyhow, bail, ensure};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, Metadata, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub(crate) const MANIFEST: &str = ".agents/managed.json";
const VERSION: &str = ".agents/VERSION";
const LOCK: &str = ".broccoli-upgrade";
const LEGACY: &str = ".work/legacy-acceptance.json";

fn core(path: &str) -> bool {
    static CORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^\.(?:agents|codex)/(?:[A-Za-z0-9_-][A-Za-z0-9._-]*/)*[A-Za-z0-9_-][A-Za-z0-9._-]*$",
        )
        .unwrap()
    });
    matches!(path, "docs/extension-layer.md" | "docs/artifacts.md") || CORE.is_match(path)
}

pub(crate) fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub(crate) fn stat(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn private_file(stat: &Metadata) -> bool {
    if !stat.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        stat.nlink() == 1
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub(crate) fn local(root: &Path, path: &str) -> Result<Option<Vec<u8>>> {
    let mut parts = path.split('/').peekable();
    let mut file = root.to_path_buf();
    while let Some(part) = parts.next() {
        ensure!(
            !matches!(part, "" | "." | "..") && !part.contains('\\'),
            "Unsafe path: {path}"
        );
        file.push(part);
        let Some(stat) = stat(&file)? else {
            return Ok(None);
        };
        if parts.peek().is_some() {
            ensure!(stat.is_dir(), "Unsafe directory: {}", file.display());
        } else {
            ensure!(private_file(&stat), "Unsafe file: {path}");
        }
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    use std::io::Read;
    let mut opened = options.open(&file)?;
    ensure!(private_file(&opened.metadata()?), "Unsafe file: {path}");
    let mut bytes = Vec::new();
    opened.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

pub(crate) fn work_entries(root: &Path) -> Result<Vec<String>> {
    let work = root.join(".work");
    let Some(metadata) = stat(&work)? else {
        return Ok(Vec::new());
    };
    ensure!(metadata.is_dir(), "Unsafe .work directory");
    let mut names = Vec::new();
    for entry in fs::read_dir(work)? {
        if let Ok(name) = entry?.file_name().into_string() {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(names)
}

pub(crate) fn check_idle(root: &Path, allow_unfinished: bool) -> Result<()> {
    static CHECKPOINT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,62}\.yaml$").unwrap());
    for name in work_entries(root)? {
        ensure!(!name.ends_with(".writer"), "Busy workflow: {name}");
        if name.ends_with(".writer.sqlite") {
            crate::workflow::probe_writer(root, &name)?;
        }
        if !CHECKPOINT.is_match(&name) {
            continue;
        }
        let text = local(root, &format!(".work/{name}"))?
            .with_context(|| format!("Invalid workflow: {name}"))?;
        let parsed: Value =
            serde_saphyr::from_slice(&text).map_err(|_| anyhow!("Invalid workflow: {name}"))?;
        let status = parsed["status"].as_str().unwrap_or_default();
        ensure!(
            matches!(status, "active" | "blocked" | "done"),
            "Invalid workflow: {name}"
        );
        ensure!(
            allow_unfinished || status == "done",
            "Unfinished workflow: {name}"
        );
    }
    Ok(())
}

pub(crate) fn version_number(version: &str) -> Option<[u64; 3]> {
    let mut numbers = version.split('.');
    let mut result = [0; 3];
    for slot in &mut result {
        let component = numbers.next()?;
        if component.is_empty() || !component.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *slot = component.parse().ok()?;
    }
    numbers.next().is_none().then_some(result)
}

pub(crate) struct Previous {
    pub installed: String,
    pub files: IndexMap<String, String>,
    skills: Value,
}

pub(crate) fn previous(
    source: &Path,
    root: &Path,
    version: &str,
    raw: Option<Vec<u8>>,
) -> Result<Previous> {
    let installed = local(root, VERSION)?
        .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
        .unwrap_or_default();
    let before = version_number(&installed)
        .with_context(|| format!("Missing or invalid Broccoli version in {}", root.display()))?;
    ensure!(
        before <= version_number(version).context("Invalid target version")?,
        "Refusing to downgrade {installed}"
    );
    let raw = match raw {
        Some(raw) => raw,
        None if installed == "0.6.0" => fs::read(source.join("scripts/managed-0.6.0.json"))?,
        None => bail!("Missing {MANIFEST}. Restore the recorded install before upgrading."),
    };
    let manifest: Value = serde_json::from_slice(&raw)?;
    ensure!(
        manifest["version"] == installed
            && manifest["files"][VERSION] == sha(format!("{installed}\n").as_bytes()),
        "Installation manifest/version mismatch"
    );
    let mut files = IndexMap::new();
    for (path, digest) in manifest["files"]
        .as_object()
        .context("Installation manifest/version mismatch")?
    {
        let digest = digest.as_str().unwrap_or_default();
        ensure!(
            core(path)
                && !path.eq_ignore_ascii_case(MANIFEST)
                && digest.len() == 64
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
            "Invalid managed entry: {path}"
        );
        files.insert(path.to_owned(), digest.to_owned());
    }
    Ok(Previous {
        installed,
        files,
        skills: manifest["skills"].clone(),
    })
}

pub(crate) struct Change {
    pub path: String,
    pub old: Option<Vec<u8>>,
    pub body: Option<Vec<u8>>,
    pub mode: Option<u32>,
}

fn make_parents(root: &Path, path: &str, created: &mut Vec<PathBuf>) -> Result<()> {
    let mut current = root.to_path_buf();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            break;
        }
        current.push(part);
        match stat(&current)? {
            Some(stat) => ensure!(stat.is_dir(), "Unsafe directory: {}", current.display()),
            None => {
                fs::create_dir(&current)?;
                created.push(current.clone());
            }
        }
    }
    Ok(())
}

fn create_file(path: &Path, data: &[u8], mode: Option<u32>) -> Result<()> {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    if let Some(mode) = mode {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    let mut file = options.open(path)?;
    file.write_all(data)?;
    #[cfg(unix)]
    if let Some(mode) = mode {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

fn original_mode(path: &Path, fallback: Option<u32>) -> Result<Option<u32>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(stat(path)?.map(|stat| stat.mode() & 0o777).or(fallback))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(fallback)
    }
}

pub(crate) fn apply(
    root: &Path,
    changes: &[Change],
    allow_unfinished: bool,
    check: impl FnOnce() -> Result<()>,
    validate: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let journal = root.join(LOCK);
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&journal)?;
    let mut applied = Vec::new();
    let mut created = Vec::new();

    let result = (|| -> Result<()> {
        let paths: Vec<_> = changes.iter().map(|change| &change.path).collect();
        fs::write(journal.join("paths.json"), serde_json::to_vec(&paths)?)?;
        check_idle(root, allow_unfinished)?;
        check()?;
        for (index, change) in changes.iter().enumerate() {
            let destination = root.join(&change.path);
            let backup = journal.join(index.to_string());
            ensure!(
                local(root, &change.path)? == change.old,
                "Concurrent change to {}",
                change.path
            );
            make_parents(root, &change.path, &mut created)?;
            if change.old.is_some() {
                fs::rename(&destination, &backup)?;
            }
            applied.push((index, false));
            if let Some(body) = &change.body {
                let permissions = original_mode(&backup, change.mode)?;
                create_file(&destination, body, permissions)?;
                applied.last_mut().unwrap().1 = true;
            }
        }
        validate()
    })();

    if let Err(error) = result {
        let recovery = (|| -> Result<()> {
            let mut conflicts = Vec::new();
            for (index, written) in applied.into_iter().rev() {
                let change = &changes[index];
                let destination = root.join(&change.path);
                if let Some(current) = local(root, &change.path)? {
                    if !written || change.body.as_ref() != Some(&current) {
                        conflicts.push(change.path.as_str());
                        continue;
                    }
                    fs::remove_file(&destination)?;
                }
                if change.old.is_some() {
                    fs::hard_link(journal.join(index.to_string()), &destination)?;
                }
            }
            ensure!(
                conflicts.is_empty(),
                "Concurrent change to {}",
                conflicts.join(", ")
            );
            for directory in created.into_iter().rev() {
                fs::remove_dir(directory)?;
            }
            Ok(())
        })();
        if let Err(recovery) = recovery {
            bail!(
                "{error}. Restore backups in {}: {recovery}",
                journal.display()
            );
        }
        fs::remove_dir_all(journal)?;
        return Err(error);
    }
    fs::remove_dir_all(journal)?;
    for change in changes {
        if change.body.is_some() || !change.path.starts_with(".agents/skills/") {
            continue;
        }
        let mut directory = root.join(&change.path);
        while directory.pop() && directory.starts_with(root.join(".agents/skills")) {
            if fs::remove_dir(&directory).is_err() {
                break;
            }
        }
    }
    Ok(())
}

pub(crate) fn upgrade(
    source: &Path,
    version: &str,
    target: &Path,
    dry_run: bool,
    choice: Option<&str>,
    resume: bool,
) -> Result<bool> {
    let root = std::path::absolute(target)?;
    ensure!(
        stat(&root)?.is_some_and(|stat| stat.is_dir()),
        "Expected an existing project directory"
    );
    let journal = root.join(LOCK);
    ensure!(
        stat(&journal)?.is_none(),
        "Check unfinished upgrade in {}",
        journal.display()
    );
    let prior = previous(source, &root, version, local(&root, MANIFEST)?)?;
    let skills = choice.or_else(|| prior.skills.as_str());
    ensure!(
        prior.skills.is_null() || prior.skills.is_string(),
        "Invalid managed skill selection"
    );

    let eligible = prior.installed == "0.9.0" && version == "0.10.0";
    ensure!(
        !resume || eligible,
        "--resume-workflows requires a 0.9.0 to 0.10.0 workflow upgrade"
    );
    let migration = if eligible {
        check_idle(&root, resume)?;
        ensure!(
            local(&root, LEGACY)?.is_none(),
            "Legacy history already captured. Resolve {LEGACY} before upgrading."
        );
        Some(roadmap::legacy_bytes(&root)?)
    } else {
        check_idle(&root, true)?;
        None
    };

    let mut files = IndexMap::new();
    let list = fs::read_to_string(source.join("templates/files.txt"))?;
    for path in list.trim().lines().filter(|path| core(path)) {
        let body =
            local(source, path)?.with_context(|| format!("Invalid core template: {path}"))?;
        ensure!(
            path != MANIFEST && path != VERSION && files.insert(path.to_owned(), body).is_none(),
            "Invalid core template: {path}"
        );
    }

    if let Some(choice) = skills.filter(|choice| *choice != "recommended") {
        let mut selected = files
            .iter()
            .map(|(name, body)| Ok((name.clone(), String::from_utf8(body.clone())?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        crate::components::select(&mut selected, choice, true)?;
        files.retain(|name, body| {
            if let Some(value) = selected.remove(name) {
                *body = value.into_bytes();
                true
            } else {
                false
            }
        });
    }

    // Identical unmanaged bytes remain under project ownership.
    let mut unmanaged = Vec::new();
    for (path, body) in &files {
        if !prior.files.contains_key(path) && local(&root, path)?.as_ref() == Some(body) {
            unmanaged.push(path.to_owned());
        }
    }
    for path in unmanaged {
        files.shift_remove(&path);
    }
    files.insert(VERSION.into(), format!("{version}\n").into_bytes());
    let inventory: BTreeMap<_, _> = files.iter().map(|(path, body)| (path, sha(body))).collect();
    let mut data = json!({"version":version,"files":inventory});
    if let Some(skills) = skills {
        data["skills"] = json!(skills);
    }
    files.insert(
        MANIFEST.into(),
        format!("{}\n", serde_json::to_string_pretty(&data)?).into_bytes(),
    );
    let mut changes = Vec::new();
    let mut seen = HashSet::new();
    let mut conflicts = Vec::new();
    for path in prior
        .files
        .keys()
        .chain(files.keys())
        .filter(|path| seen.insert(*path))
    {
        let old = local(&root, path)?;
        let body = files.get(path);
        if old.as_ref() == body {
            continue;
        }
        if path != MANIFEST
            && old.as_ref().map(|bytes| sha(bytes)).as_ref() != prior.files.get(path)
        {
            conflicts.push(path.as_str());
            continue;
        }
        changes.push(Change {
            path: path.clone(),
            old,
            body: body.cloned(),
            mode: None,
        });
    }
    ensure!(
        conflicts.is_empty(),
        "Managed file conflicts. No files written:\n{}",
        conflicts.join("\n")
    );
    if let Some(migration) = &migration {
        changes.insert(
            0,
            Change {
                path: LEGACY.into(),
                old: None,
                body: Some(migration.clone()),
                mode: Some(0o600),
            },
        );
    }
    if !changes.is_empty() {
        if migration.is_none() {
            check_idle(&root, false)?;
        }
        if !dry_run {
            apply(
                &root,
                &changes,
                resume,
                || {
                    if let Some(bytes) = &migration {
                        ensure!(
                            roadmap::legacy_bytes(&root)? == *bytes,
                            "Workflow history changed during upgrade. Retry with workflows idle."
                        );
                    }
                    Ok(())
                },
                || Ok(()),
            )?;
        }
    }
    println!(
        "{} {} → {version} · {} changes",
        if dry_run { "Preview" } else { "Upgrade" },
        prior.installed,
        changes.len()
    );
    for change in changes {
        let action = if change.old.is_none() {
            "add"
        } else if change.body.is_some() {
            "update"
        } else {
            "remove"
        };
        println!("{action} {}", change.path);
    }
    Ok(true)
}

pub fn run(args: &[String]) -> Result<bool> {
    let Some((target, flags)) = args.split_first() else {
        return Ok(false);
    };
    if target.is_empty()
        || target.starts_with('-')
        || flags
            .iter()
            .any(|arg| !matches!(arg.as_str(), "--dry-run" | "--resume-workflows"))
        || args.iter().collect::<HashSet<_>>().len() != args.len()
    {
        return Ok(false);
    }
    upgrade(
        generator::root()?,
        &generator::version()?,
        Path::new(target),
        flags.iter().any(|arg| arg == "--dry-run"),
        None,
        flags.iter().any(|arg| arg == "--resume-workflows"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn idle_pooled_writer_database_does_not_block_an_upgrade() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join(".work")).unwrap();
        let lock = rusqlite::Connection::open(root.join(".work/task.writer.sqlite")).unwrap();
        lock.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(
            check_idle(root, true)
                .unwrap_err()
                .to_string()
                .contains("Busy workflow: task.writer.sqlite")
        );
        drop(lock);
        check_idle(root, true).unwrap();
    }

    #[test]
    fn validation_failure_restores_previous_bytes_and_removes_created_files() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("existing"), b"before").unwrap();
        let changes = [
            Change {
                path: "existing".into(),
                old: Some(b"before".to_vec()),
                body: Some(b"after".to_vec()),
                mode: None,
            },
            Change {
                path: "created/child".into(),
                old: None,
                body: Some(b"new".to_vec()),
                mode: None,
            },
        ];
        let error = apply(
            root,
            &changes,
            false,
            || Ok(()),
            || bail!("Validation failed"),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "Validation failed");
        assert_eq!(fs::read(root.join("existing")).unwrap(), b"before");
        assert!(!root.join("created").exists());
        assert!(!root.join(LOCK).exists());
    }

    #[test]
    fn conflicting_write_remains_available_with_original_backup() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("existing"), b"before").unwrap();
        let change = Change {
            path: "existing".into(),
            old: Some(b"before".to_vec()),
            body: Some(b"after".to_vec()),
            mode: None,
        };
        let error = apply(
            root,
            &[change],
            false,
            || Ok(()),
            || {
                fs::write(root.join("existing"), b"concurrent")?;
                bail!("Validation failed");
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("Concurrent change to existing"));
        assert_eq!(fs::read(root.join("existing")).unwrap(), b"concurrent");
        assert_eq!(fs::read(root.join(LOCK).join("0")).unwrap(), b"before");
    }
}
