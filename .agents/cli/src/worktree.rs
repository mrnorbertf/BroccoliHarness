use crate::{revision, roadmap};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

fn git(cwd: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(cwd).args(args).output()?;
    ensure!(
        output.status.success(),
        "Git {} failed: {}",
        args[0],
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

fn path_name(path: &Path) -> Result<&str> {
    path.to_str().context("Invalid task worktree path")
}

fn task_id(state: &Value) -> Result<&str> {
    let id = state["change"].as_str().context("Invalid checkpoint")?;
    let mut bytes = id.bytes();
    ensure!(
        id.len() <= 63
            && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
            && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
        "Invalid task ID"
    );
    Ok(id)
}

fn branch(state: &Value) -> Result<String> {
    let id = task_id(state)?;
    let attempt = state["worktree"]["attempt"].as_u64().unwrap_or(1);
    Ok(if attempt > 1 {
        format!("codex/{id}-{attempt}")
    } else {
        format!("codex/{id}")
    })
}

fn initialize_directory(path: &Path, message: &str) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(stat) => ensure!(stat.is_dir(), "{message}"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(path)?,
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn clean(path: &Path) -> Result<bool> {
    Ok(matches!(inspect(path)?, Some(files) if files.is_empty()))
}

// None means local changes. Only ignored, whole directories may be archived.
fn inspect(path: &Path) -> Result<Option<Vec<PathBuf>>> {
    let listing = git(path, &["ls-files", "-v", "-z"])?;
    if listing.split('\0').any(|entry| {
        let bytes = entry.as_bytes();
        bytes.get(1) == Some(&b' ') && (bytes[0].is_ascii_lowercase() || bytes[0] == b'S')
    }) {
        return Ok(None);
    }
    if !git(path, &["status", "--porcelain", "--untracked-files=all"])?.is_empty() {
        return Ok(None);
    }
    // Removing a worktree also removes ignored files. Only discard known build output.
    const BUILD: &[&str] = &[
        "node_modules",
        "target",
        "dist",
        "test-results",
        "playwright-report",
    ];
    let ignored = git(
        path,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "-z",
        ],
    )?;
    let mut evidence = Vec::new();
    for name in ignored.split_terminator('\0') {
        if matches!(name, ".work/" | "graphify-out/") {
            let dir = path.join(name.trim_end_matches('/'));
            if !fs::symlink_metadata(&dir)?.is_dir() || dir.join("trees").try_exists()? {
                return Ok(None);
            }
            evidence.push(dir);
        } else if !name
            .strip_suffix('/')
            .and_then(|d| d.rsplit('/').next())
            .is_some_and(|d| BUILD.contains(&d))
        {
            return Ok(None);
        }
    }
    Ok(Some(evidence))
}

fn archive(root: &Path, id: &str, evidence: &[PathBuf]) -> Result<()> {
    if evidence.is_empty() {
        return Ok(());
    }
    let parent = root.join(".work/archives");
    initialize_directory(&parent, "Expected a local archive directory")?;
    let dest = parent.join(format!("{id}-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dest)?;
    println!("Task evidence archive: {}", dest.display());
    for dir in evidence {
        fs::rename(
            dir,
            dest.join(dir.file_name().context("Invalid evidence directory")?),
        )?;
    }
    Ok(())
}

pub struct Guard {
    root: PathBuf,
    state: Value,
    start: String,
    armed: bool,
}

impl Guard {
    pub fn commit(mut self) {
        self.armed = false;
    }

    fn rollback(&self) -> Result<()> {
        let path = revision::task_dir_at(&self.root, &self.state, true)?;
        ensure!(
            git(&path, &["rev-parse", "HEAD"])? == self.start && clean(&path)?,
            "Preserved changed worktree at {}",
            path.display()
        );
        git(&self.root, &["worktree", "remove", path_name(&path)?])?;
        let reference = format!("refs/heads/{}", branch(&self.state)?);
        git(&self.root, &["update-ref", "-d", &reference, &self.start])?;
        Ok(())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if self.armed
            && let Err(error) = self.rollback()
        {
            eprintln!("{error:#}");
        }
    }
}

fn create_at(root: &Path, state: &mut Value) -> Result<Option<Guard>> {
    if state["route"] == "research" {
        return Ok(None);
    }
    let Some((repository, base, start)) = git(root, &["rev-parse", "--show-toplevel"])
        .ok()
        .zip(git(root, &["symbolic-ref", "-q", "HEAD"]).ok())
        .zip(git(root, &["rev-parse", "--verify", "HEAD"]).ok())
        .map(|((repository, base), start)| (repository, base, start))
    else {
        return Ok(None);
    };
    if Path::new(&repository).canonicalize()? != root {
        return Ok(None);
    }
    ensure!(base.starts_with("refs/heads/"), "Start from a local branch");
    initialize_directory(&root.join(".work"), "Expected a local .work directory")?;
    let trees = root.join(".work/trees");
    initialize_directory(&trees, "Expected a local worktree directory")?;
    let id = task_id(state)?.to_owned();
    let path = trees.join(&id);
    match fs::symlink_metadata(&path) {
        Ok(_) => anyhow::bail!("Worktree path already exists"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    git(
        root,
        &["check-ignore", "-q", "--", &format!(".work/trees/{id}")],
    )?;
    let attempt = state["worktree"]["attempt"]
        .as_u64()
        .unwrap_or_default()
        .checked_add(1)
        .context("Invalid worktree attempt")?;
    let token = uuid::Uuid::new_v4().to_string();
    state["worktree"] = json!({"base":base,"token":token,"attempt":attempt});
    if !git(root, &["status", "--porcelain"])?.is_empty() {
        println!("Starting from HEAD. Uncommitted changes stay in the initiating checkout.");
    }
    git(
        root,
        &[
            "worktree",
            "add",
            "-b",
            &branch(state)?,
            path_name(&path)?,
            &start,
        ],
    )?;
    let admin = git(&path, &["rev-parse", "--absolute-git-dir"])?;
    let marker = Path::new(&admin).join("broccoli-task");
    let mut file = OpenOptions::new();
    file.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        file.mode(0o600);
    }
    file.open(marker)?.write_all(token.as_bytes())?;
    Ok(Some(Guard {
        root: root.to_owned(),
        state: json!({"change":id,"worktree":state["worktree"]}),
        start,
        armed: true,
    }))
}

pub fn create(state: &mut Value) -> Result<Option<Guard>> {
    create_at(&std::env::current_dir()?, state)
}

fn receipt(root: &Path, id: &str) -> PathBuf {
    root.join(".work").join(format!("cleanup-{id}.pending"))
}

fn retirement(state: &Value, tip: &str) -> Result<Value> {
    Ok(json!([
        state["worktree"]["token"],
        branch(state)?,
        state["worktree"]["base"],
        tip
    ]))
}

fn retire_branch(root: &Path, state: &Value, pending: &Path) -> Result<()> {
    if !pending.try_exists()? {
        return Ok(());
    }
    ensure!(
        pending.symlink_metadata()?.is_file(),
        "Invalid cleanup receipt"
    );
    let saved: Value = serde_json::from_slice(&fs::read(pending)?)?;
    let tip = saved[3].as_str().context("Missing cleanup tip")?;
    ensure!(
        saved == retirement(state, tip)? && saved[0].as_str().is_some_and(|v| !v.is_empty()),
        "Cleanup ownership changed"
    );
    let name = format!("refs/heads/{}", branch(state)?);
    let base = saved[2].as_str().context("Missing base")?;
    ensure!(
        base.starts_with("refs/heads/") && base != name,
        "Invalid cleanup base"
    );
    let current = git(
        root,
        &[
            "for-each-ref",
            "--format=%(objectname):%(symref):%(worktreepath)",
            &name,
        ],
    )?;
    if current == format!("{tip}::")
        && git(root, &["merge-base", "--is-ancestor", tip, base]).is_ok()
    {
        git(root, &["update-ref", "--no-deref", "-d", &name, tip])?;
        // A concurrent checkout can claim the branch between inspection and deletion.
        let marker = format!("branch {name}");
        if git(root, &["worktree", "list", "--porcelain", "-z"])
            .is_ok_and(|list| !list.split('\0').any(|line| line == marker))
        {
            println!("Removed merged local branch: {name}");
        } else {
            git(root, &["update-ref", "--no-deref", &name, tip, ""])?;
            println!("Restored local branch after checkout check: {name}");
        }
    } else if !current.is_empty() {
        println!("Kept local branch (changed, checked out or not merged): {name}");
    }
    fs::remove_file(pending)?;
    Ok(())
}

fn disk_usage(path: &Path) -> String {
    Command::new("du")
        .arg("-sk")
        .arg(path)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok())
        .map(|kb| format!("{} bytes", kb.saturating_mul(1024)))
        .unwrap_or_else(|| "unknown".into())
}

fn cleanup_at(root: &Path, state: &Value) -> Result<()> {
    if state["worktree"].is_null() || state["status"] != "done" {
        return Ok(());
    }
    let id = task_id(state)?;
    let pending = receipt(root, id);
    if !root.join(".work/trees").join(id).try_exists()? {
        return retire_branch(root, state, &pending);
    }
    let path = revision::task_dir_at(root, state, true)?;
    let base = state["worktree"]["base"]
        .as_str()
        .filter(|base| base.starts_with("refs/heads/"))
        .context("Expected a local base branch")?;
    let tip = git(&path, &["rev-parse", "HEAD"])?;
    let Some(evidence) = inspect(&path)? else {
        println!("Kept worktree with local files: {}", path.display());
        return Ok(());
    };
    if git(root, &["merge-base", "--is-ancestor", &tip, base]).is_err() {
        println!("Kept worktree pending merge: {}", path.display());
        return Ok(());
    }
    archive(root, id, &evidence)?;
    let size = disk_usage(&path);
    let checked = revision::task_dir_at(root, state, true)?;
    ensure!(
        git(&checked, &["rev-parse", "HEAD"])? == tip && clean(&path)?,
        "Task changed. Retry cleanup"
    );
    let record = retirement(state, &tip)?;
    // The live registration authorizes refreshing a stale or interrupted receipt.
    let mut file = tempfile::NamedTempFile::new_in(root.join(".work"))?;
    file.write_all(&serde_json::to_vec(&record)?)?;
    file.as_file().sync_all()?;
    file.persist(&pending)?;
    git(root, &["worktree", "remove", path_name(&path)?])?;
    println!(
        "Removed merged worktree: {} (estimated footprint: {size})",
        path.display()
    );
    retire_branch(root, state, &pending)
}

pub fn merge(state: &Value) -> Result<bool> {
    let root = std::env::current_dir()?;
    merge_at(&root, state, crate::workflow::integration)
}

struct Member<'a> {
    path: PathBuf,
    base: &'a str,
    tip: String,
    accepted: &'a Value,
}

fn member<'a>(root: &Path, state: &'a Value) -> Result<Member<'a>> {
    ensure!(
        !state["worktree"].is_null() && state["status"] == "done",
        "Complete the managed task before merging"
    );
    let id = task_id(state)?;
    ensure!(
        root.join(".work/trees").join(id).exists(),
        "No managed worktree to merge"
    );
    if let Some(issue) = roadmap::completion_issue_at(root, state)? {
        anyhow::bail!("Cannot merge or clean up {id} — {issue}");
    }
    let path = revision::task_dir_at(root, state, true)?;
    let base = state["worktree"]["base"]
        .as_str()
        .filter(|v| v.starts_with("refs/heads/"))
        .context("Expected a local base branch")?;
    let tip = git(&path, &["rev-parse", "HEAD"])?;
    ensure!(
        inspect(&path)?.is_some(),
        "Save local changes before merging"
    );
    ensure!(
        git(root, &["symbolic-ref", "HEAD"])? == base,
        "Switch to the original base branch"
    );
    let accepted = state["history"]
        .as_array()
        .and_then(|h| h.iter().rfind(|e| e["action"] == "verify"))
        .context("Missing verification")?;
    ensure!(
        accepted["revision"] == tip,
        "Commit changes before verification and verify the final commit before merging"
    );
    Ok(Member {
        path,
        base,
        tip,
        accepted,
    })
}

fn merge_at(
    root: &Path,
    state: &Value,
    integrate: impl FnOnce(&Value, &Path, &str, &Value) -> Result<bool>,
) -> Result<bool> {
    let Member {
        path,
        base,
        tip,
        accepted,
    } = member(root, state)?;
    // Focused acceptance needs a fresh full integration run before any merge.
    if accepted["verification"]["level"] != "full" {
        if accepted["verification"]["level"] != "focused"
            || !integrate(state, &path, &tip, accepted)?
        {
            return Ok(false);
        }
        let checked = revision::task_dir_at(root, state, true)?;
        ensure!(
            git(root, &["symbolic-ref", "HEAD"])? == base
                && git(&checked, &["rev-parse", "HEAD"])? == tip
                && inspect(&path)?.is_some(),
            "Base branch or task changed during integration checks"
        );
    }
    fast_forward(root, &tip)?;
    cleanup_at(root, state)?;
    Ok(true)
}

fn fast_forward(root: &Path, sha: &str) -> Result<()> {
    git(
        root,
        &[
            "merge",
            "--ff-only",
            "--no-squash",
            "--no-overwrite-ignore",
            sha,
        ],
    )?;
    Ok(())
}

pub(crate) fn series(ids: &[String]) -> Result<()> {
    let root = std::env::current_dir()?;
    let head = git(&root, &["rev-parse", "HEAD"])?;
    let original = revision::revision(&root)?;
    ensure!(
        revision::without_roadmap(&root)? == head,
        "Save changes outside ROADMAP.md before integrating"
    );
    let states = ids
        .iter()
        .map(|id| roadmap::load_task(&root, id).map(|(_, state)| state))
        .collect::<Result<Vec<_>>>()?;
    let members = states
        .iter()
        .map(|state| {
            let item = member(&root, state)?;
            ensure!(
                state["verificationBase"] == head
                    && item.tip != head
                    && matches!(
                        item.accepted["verification"]["level"].as_str(),
                        Some("focused" | "full")
                    ),
                "Expected verified tasks from the current base commit"
            );
            git(&root, &["merge-base", "--is-ancestor", &head, &item.tip])?;
            Ok(item)
        })
        .collect::<Result<Vec<_>>>()?;

    // Build the merge objects without checking out conflicts or rewriting task branches.
    let mut sha = members[0].tip.clone();
    for item in &members[1..] {
        let tree = git(&root, &["merge-tree", "--write-tree", &sha, &item.tip])
            .context("Cannot combine task tips. Check for merge conflicts and Git 2.38+ support")?;
        sha = git(
            &root,
            &[
                "commit-tree",
                &tree,
                "-p",
                &sha,
                "-p",
                &item.tip,
                "-m",
                &format!("Integrate workflow series {}", ids.join(", ")),
            ],
        )?;
    }
    let temp = tempfile::Builder::new()
        .prefix("broccoli-series-")
        .tempdir()?;
    let candidate = temp.path().canonicalize()?.join("candidate");
    let path = path_name(&candidate)?;
    git(
        &root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "add",
            "--detach",
            path,
            &sha,
        ],
    )?;
    let result = (|| -> Result<()> {
        let batch = crate::verification::Batch::series(ids.to_vec(), &sha);
        for (state, item) in states.iter().zip(&members) {
            ensure!(
                revision::revision(&candidate)? == sha,
                "Series candidate changed"
            );
            ensure!(
                crate::workflow::integration_run(
                    state,
                    &candidate,
                    &sha,
                    item.accepted,
                    Some(&batch)
                )?,
                "Unsupported series verification"
            );
        }
        ensure!(
            revision::revision(&candidate)? == sha,
            "Series candidate changed"
        );
        Ok(())
    })();
    git(&root, &["worktree", "remove", "--force", path])?;
    result?;

    for (id, item) in ids.iter().zip(&members) {
        let (_, current) = roadmap::load_task(&root, id)?;
        let checked = member(&root, &current)?;
        ensure!(
            checked.tip == item.tip && checked.base == item.base,
            "Series member changed during CI"
        );
    }
    ensure!(
        revision::revision(&root)? == original
            && git(&root, &["symbolic-ref", "HEAD"])? == members[0].base,
        "Base changed during series verification"
    );
    fast_forward(&root, &sha)?;
    ensure!(
        git(&root, &["rev-parse", "HEAD"])? == sha,
        "HEAD differs from the verified commit. Inspect the base before cleanup"
    );
    println!("Integrated series at {sha}");
    let mut pending = Vec::new();
    for (id, state) in ids.iter().zip(&states) {
        if let Err(error) = cleanup_at(&root, state) {
            eprintln!("{error:#}. Retry workflow cleanup {id}");
            pending.push(id);
        }
    }
    ensure!(
        pending.is_empty(),
        "Series integrated with pending cleanup: {pending:?}"
    );
    Ok(())
}

pub fn cleanup(state: &Value) -> Result<()> {
    cleanup_at(&std::env::current_dir()?, state)
}

pub fn sweep() -> Result<()> {
    let root = std::env::current_dir()?;
    for id in roadmap::task_ids(&root)? {
        if !root.join(".work/trees").join(&id).exists() && !receipt(&root, &id).exists() {
            continue;
        }
        let outcome =
            roadmap::load_task(&root, &id).and_then(|(_, state)| cleanup_at(&root, &state));
        if let Err(error) = outcome {
            eprintln!("Kept task worktree: {id} {error:#}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    fn repository() -> (TempDir, PathBuf) {
        let dir = tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        git(&root, &["init", "-q"]).unwrap();
        fs::write(
            root.join(".gitignore"),
            ".work/\n.env\ngraphify-out/\ntarget/\n",
        )
        .unwrap();
        fs::write(root.join("input"), "initial\n").unwrap();
        git(&root, &["add", ".gitignore", "input"]).unwrap();
        commit(&root);
        (dir, root)
    }

    fn commit(root: &Path) {
        git(
            root,
            &[
                "-c",
                "user.name=Worktree Test",
                "-c",
                "user.email=worktree@example.invalid",
                "commit",
                "-qm",
                "Fixture",
                "--allow-empty",
                "--no-gpg-sign",
            ],
        )
        .unwrap();
    }

    #[test]
    fn rollback_removes_only_the_owned_pristine_worktree() {
        let (_directory, root) = repository();
        let mut state = json!({"change":"first","route":"feature"});
        let guard = create_at(&root, &mut state).unwrap().unwrap();
        let path = revision::task_dir_at(&root, &state, true).unwrap();
        assert!(path.is_dir());
        drop(guard);
        assert!(!path.exists());
        assert!(git(&root, &["show-ref", "--verify", "refs/heads/codex/first"]).is_err());
    }

    #[test]
    fn rollback_preserves_new_local_files_even_when_git_ignores_them() {
        let (_directory, root) = repository();
        let mut state = json!({"change":"private","route":"feature"});
        let guard = create_at(&root, &mut state).unwrap().unwrap();
        let path = revision::task_dir_at(&root, &state, true).unwrap();
        fs::write(path.join(".env"), "only here").unwrap();
        drop(guard);
        assert_eq!(fs::read_to_string(path.join(".env")).unwrap(), "only here");
    }

    #[test]
    fn merge_requires_the_verified_clean_commit_and_full_ci() {
        let (_dir, root) = repository();
        let mut state = json!({"change":"merge-test","route":"feature"});
        create_at(&root, &mut state).unwrap().unwrap().commit();
        let path = revision::task_dir_at(&root, &state, true).unwrap();
        commit(&path);
        let tip = git(&path, &["rev-parse", "HEAD"]).unwrap();
        state["status"] = json!("done");
        state["revision"] = json!(tip);
        state["history"] = json!([
            {"action":"verify","stage":"verify","status":"active","revision":tip,
              "verification":{"level":"focused","steps":[{"name":"Tests","status":"passed"}]}},
            {"action":"pass","stage":"deliver","status":"done","revision":tip}
        ]);
        let mut requested = false;
        assert!(
            !merge_at(&root, &state, |_, candidate, revision, _| {
                requested = true;
                assert_eq!(candidate, path);
                assert_eq!(revision, tip);
                Ok(false)
            })
            .unwrap()
        );
        assert!(requested);
        assert_ne!(git(&root, &["rev-parse", "HEAD"]).unwrap(), tip);
        state["history"][0]["verification"]["level"] = json!("full");
        fs::write(path.join("untracked"), "local").unwrap();
        assert!(merge_at(&root, &state, |_, _, _, _| panic!("Already fully verified")).is_err());
        fs::remove_file(path.join("untracked")).unwrap();
        assert!(merge_at(&root, &state, |_, _, _, _| panic!("Already fully verified")).unwrap());
        assert_eq!(git(&root, &["rev-parse", "HEAD"]).unwrap(), tip);
        assert!(!path.exists());
    }

    mod merged_cleanup {
        use super::*;
        #[test]
        fn retire_a_merged_task() {
            let (_directory, root) = repository();
            let mut state = json!({"change":"old","route":"feature","status":"done","scope":["ui"],"history":[]});
            create_at(&root, &mut state).unwrap().unwrap().commit();
            let path = revision::task_dir_at(&root, &state, true).unwrap();
            for name in [".work", "graphify-out"] {
                fs::create_dir(path.join(name)).unwrap();
                fs::write(path.join(name).join("report"), name).unwrap();
            }
            assert!(merge_at(&root, &state, |_, _, _, _| panic!()).is_err());
            fs::write(path.join(".env"), "private").unwrap();
            cleanup_at(&root, &state).unwrap();
            assert!(path.join(".work/report").exists());
            fs::remove_file(path.join(".env")).unwrap();
            fs::write(receipt(&root, "old"), "[").unwrap();
            fs::create_dir(path.join("target")).unwrap();
            fs::write(path.join("target/build"), [1; 4096]).unwrap();
            fs::write(root.join("shared"), "cache").unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(root.join("shared"), path.join("target/shared")).unwrap();
            cleanup_at(&root, &state).unwrap();
            assert!(!path.exists());
            assert_eq!(fs::read_to_string(root.join("shared")).unwrap(), "cache");
            let archive = fs::read_dir(root.join(".work/archives"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            for name in [".work", "graphify-out"] {
                assert_eq!(
                    fs::read_to_string(archive.join(name).join("report")).unwrap(),
                    name
                );
            }
            cleanup_at(&root, &state).unwrap();
        }
    }

    #[test]
    fn cleanup_waits_for_commit_integration_and_retires_the_branch() {
        let (_directory, root) = repository();
        let mut state = json!({"change":"next","route":"feature"});
        create_at(&root, &mut state).unwrap().unwrap().commit();
        let path = revision::task_dir_at(&root, &state, true).unwrap();
        commit(&path);
        let revision = git(&path, &["rev-parse", "HEAD"]).unwrap();
        state["status"] = json!("done");
        state["revision"] = json!(revision);
        state["history"] = json!([
            {"action":"verify","stage":"verify","status":"active","revision":revision,
            "verification":{"level":"focused","steps":[{"name":"Tests","status":"passed"}]}},
            {"action":"pass","stage":"deliver","status":"done","revision":revision}
        ]);
        cleanup_at(&root, &state).unwrap();
        assert!(path.exists());

        git(&root, &["merge", "--ff-only", "refs/heads/codex/next"]).unwrap();
        git(&path, &["update-index", "--assume-unchanged", "input"]).unwrap();
        cleanup_at(&root, &state).unwrap();
        assert!(path.exists());

        git(&path, &["update-index", "--no-assume-unchanged", "input"]).unwrap();
        cleanup_at(&root, &state).unwrap();
        assert!(!path.exists());
        assert!(git(&root, &["show-ref", "--verify", "refs/heads/codex/next"]).is_err());
    }

    mod task_resource_cleanup {
        use super::*;
        #[test]
        fn resume_only_the_recorded_tip() {
            for case in ["unchanged", "advanced", "checked-out", "no-receipt"] {
                let (_dir, root) = repository();
                let mut state = json!({"change":"retry","route":"feature","status":"done"});
                create_at(&root, &mut state).unwrap().unwrap().commit();
                let path = revision::task_dir_at(&root, &state, true).unwrap();
                let tip = git(&path, &["rev-parse", "HEAD"]).unwrap();
                if case != "no-receipt" {
                    fs::write(
                        receipt(&root, "retry"),
                        retirement(&state, &tip).unwrap().to_string(),
                    )
                    .unwrap();
                }
                git(&root, &["worktree", "remove", path_name(&path).unwrap()]).unwrap();
                if case == "advanced" {
                    commit(&root);
                    git(&root, &["branch", "-f", "codex/retry", "HEAD"]).unwrap();
                } else if case == "checked-out" {
                    git(&root, &["checkout", "codex/retry"]).unwrap();
                }
                cleanup_at(&root, &state).unwrap();
                cleanup_at(&root, &state).unwrap();
                assert_eq!(
                    git(&root, &["show-ref", "--verify", "refs/heads/codex/retry"]).is_ok(),
                    case != "unchanged"
                );
            }
        }
    }
}
