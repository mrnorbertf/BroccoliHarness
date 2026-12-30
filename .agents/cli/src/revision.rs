use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let r = Command::new("git").current_dir(dir).args(args).output()?;
    ensure!(r.status.success(), "Git {} failed", args[0]);
    Ok(String::from_utf8(r.stdout)?)
}
pub fn directory(s: &Value) -> Result<PathBuf> {
    task_dir(s, false)
}
pub fn task_dir(s: &Value, quiet: bool) -> Result<PathBuf> {
    task_dir_at(&std::env::current_dir()?, s, quiet)
}
pub fn task_dir_at(root: &Path, s: &Value, quiet: bool) -> Result<PathBuf> {
    let root = root.canonicalize()?;
    if s["worktree"].is_null() {
        return Ok(root);
    }
    let id = s["change"].as_str().context("Invalid checkpoint")?;
    ensure!(
        regex::Regex::new("^[a-z][a-z0-9-]{0,62}$")?.is_match(id)
            && s["worktree"]["token"]
                .as_str()
                .is_some_and(|v| !v.is_empty())
            && s["worktree"]["attempt"].as_u64().is_some_and(|v| v > 0),
        "Invalid task tree"
    );
    let dir = root.join(".work/trees").join(id);
    let attempt = s["worktree"]["attempt"].as_u64().unwrap_or(1);
    let branch = if attempt > 1 {
        format!("codex/{id}-{attempt}")
    } else {
        format!("codex/{id}")
    };
    let common = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    ensure!(
        dir.canonicalize()? == dir
            && Path::new(git(&dir, &["rev-parse", "--show-toplevel"])?.trim_end())
                .canonicalize()?
                == dir
            && git(&dir, &common)? == git(&root, &common)?
            && git(&dir, &["symbolic-ref", "HEAD"])?.trim_end() == format!("refs/heads/{branch}"),
        "Check the registered task worktree and branch for {id}"
    );
    let marker = Path::new(git(&dir, &["rev-parse", "--absolute-git-dir"])?.trim_end())
        .join("broccoli-task");
    ensure!(
        fs::read_to_string(marker)? == s["worktree"]["token"],
        "Invalid task tree marker"
    );
    if !quiet {
        println!("Task worktree: {} · {branch}", dir.display());
    }
    Ok(dir)
}
fn files(root: &Path, path: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("Invalid path"))?;
        if matches!(
            name.as_str(),
            ".git"
                | ".work"
                | "node_modules"
                | "dist"
                | "target"
                | "test-results"
                | "playwright-report"
                | "coverage"
                | "graphify-out"
                | ".DS_Store"
                | ".env"
        ) || name.starts_with(".env.") && name != ".env.example"
        {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            files(root, &entry.path(), out)?
        } else if kind.is_file() || kind.is_symlink() {
            out.push(
                entry
                    .path()
                    .strip_prefix(root)?
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/"),
            )
        }
    }
    Ok(())
}
pub fn revision(dir: &Path) -> Result<String> {
    candidate(dir, false)
}
pub fn without_roadmap(dir: &Path) -> Result<String> {
    candidate(dir, true)
}
fn candidate(dir: &Path, omit: bool) -> Result<String> {
    let head = git(dir, &["rev-parse", "--verify", "HEAD"])
        .map(|s| s.trim().to_owned())
        .unwrap_or("uncommitted".into());
    let mut paths = vec![];
    let mut staged = String::new();
    match git(
        dir,
        &[
            "ls-files",
            "--modified",
            "--others",
            "--exclude-standard",
            "-z",
        ],
    ) {
        Ok(list) => {
            paths.extend(list.split_terminator('\0').map(String::from));
            staged = git(
                dir,
                &["diff", "--cached", "--raw", "--no-abbrev", "--no-renames"],
            )?;
        }
        Err(_) if head == "uncommitted" => files(dir, dir, &mut paths)?,
        Err(e) => return Err(e),
    }
    if omit {
        paths.retain(|p| p != "ROADMAP.md");
    }
    if paths.is_empty() && staged.trim().is_empty() {
        return Ok(head);
    }
    paths.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(format!(
        "{head}+dirty.{}",
        fingerprint(dir, &paths, staged.trim())?
    ))
}
fn fingerprint(dir: &Path, paths: &[String], prefix: &str) -> Result<String> {
    let mut h = Sha256::new();
    h.update(prefix);
    for p in paths {
        let file = dir.join(p);
        match file.symlink_metadata() {
            Ok(m) => {
                #[cfg(unix)]
                let mode = {
                    use std::os::unix::fs::MetadataExt;
                    m.mode()
                };
                #[cfg(not(unix))]
                let mode = if m.is_dir() {
                    0o40777
                } else if m.permissions().readonly() {
                    0o100444
                } else {
                    0o100666
                };
                h.update(json!([p, mode, m.len()]).to_string());
                if m.is_file() {
                    h.update(fs::read(file)?)
                } else if m.is_symlink() {
                    h.update(fs::read_link(file)?.as_os_str().as_encoded_bytes())
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                h.update(json!([p, null, null]).to_string())
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(format!("{:x}", h.finalize()))
}
fn comparison_paths(dir: &Path, base: &str) -> Result<Option<Vec<String>>> {
    let mut paths = vec![];
    for args in [
        vec![
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            base,
            "HEAD",
            "--",
        ],
        vec![
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "--cached",
            "HEAD",
            "--",
        ],
        vec!["diff", "--name-only", "--no-renames", "-z", "--", "."],
        vec!["ls-files", "--others", "--exclude-standard", "-z"],
    ] {
        paths.extend(git(dir, &args)?.split_terminator('\0').map(String::from));
    }
    paths.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    paths.dedup();
    if serde_json::to_vec(&paths)?.len() > 64000 || paths.iter().any(|p| dir.join(p).is_symlink()) {
        return Ok(None);
    }
    Ok(Some(paths))
}

pub(crate) fn affected_paths(root: &Path, base: &str) -> Result<Vec<String>> {
    ensure!(
        matches!(base.len(), 40 | 64)
            && base
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f')),
        "Expected a full base commit ID"
    );
    ensure!(
        ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"]
            .iter()
            .all(|key| std::env::var_os(key).is_none()),
        "Git checkout or index is overridden"
    );
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    ensure!(
        Path::new(top.trim_end()).canonicalize()? == root,
        "Expected the Git root"
    );
    git(root, &["merge-base", "--is-ancestor", base, "HEAD"])
        .context("Base is unavailable or is not an ancestor")?;
    ensure!(
        git(
            root,
            &["rev-list", "--merges", "-1", &format!("{base}..HEAD")]
        )?
        .is_empty(),
        "Comparison contains merged history"
    );
    ensure!(
        git(root, &["ls-files", "--unmerged", "-z"])?.is_empty(),
        "Index contains unresolved conflicts"
    );
    let paths = comparison_paths(root, base)?.context("Uncertain Git paths")?;
    ensure!(!paths.is_empty(), "No changed paths");
    Ok(paths)
}

pub fn baseline(dir: &Path, base: &str) -> Result<(Value, Option<String>)> {
    if !matches!(base.len(), 40 | 64) || !base.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Ok((Value::Null, None));
    }
    let Some(mut paths) = comparison_paths(dir, base)? else {
        return Ok((Value::Null, None));
    };
    let mut inherited = json!({});
    for p in &paths {
        inherited[p] = json!(fingerprint(dir, std::slice::from_ref(p), "")?)
    }
    let docs = regex::Regex::new(r"(?i)\.(md|mdx|rst|adoc)$")?;
    let web = regex::Regex::new(r"(?i)\.(html|css|[cm]?[jt]sx?)$")?;
    paths.retain(|p| {
        !p.starts_with("changes/")
            && !docs.is_match(p)
            && (!p.starts_with("docs/") || web.is_match(p))
    });
    let implementation = if paths.is_empty() {
        None
    } else {
        Some(fingerprint(dir, &paths, "")?)
    };
    Ok((inherited, implementation))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_contents_change_revision() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("input");
        fs::write(&p, "a")?;
        let first = revision(d.path())?;
        fs::write(&p, "b")?;
        assert_ne!(revision(d.path())?, first);
        fs::write(&p, "a")?;
        assert_eq!(revision(d.path())?, first);
        Ok(())
    }
}
