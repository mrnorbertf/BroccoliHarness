use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::LazyLock,
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

const JS_RUNNER: &str = ".agents/scripts/workflow.mjs";
const NATIVE_RUNNER: &str = ".agents/cli/run.sh";
const NATIVE_MANIFEST: &str = ".agents/cli/Cargo.toml";
const PRIVATE_INDEX: &str = ".work/workspace-index";

pub(super) fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

fn task_path(root: &Path, id: &str) -> Result<PathBuf> {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,62}$").unwrap());
    ensure!(ID.is_match(id), "Invalid task ID");
    Ok(root.join(".work").join(format!("{id}.yaml")))
}

fn stat(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn read(root: &Path, name: impl AsRef<Path>) -> Result<String> {
    let path = root.join(name);
    let Some(metadata) = stat(&path)? else {
        return Ok(String::new());
    };
    ensure!(
        metadata.is_file() && path.canonicalize()? == path,
        "Unsafe project file: {}",
        path.display()
    );
    Ok(fs::read_to_string(path)?)
}

pub(super) fn task_file(root: &Path, id: &str) -> Result<Value> {
    let body = read(root, task_path(root, id)?)?;
    if body.is_empty() {
        return Ok(Value::Null);
    }
    let result: Value = serde_saphyr::from_str(&body)?;
    ensure!(
        result["version"] == 1 && result["change"] == id && result["history"].is_array(),
        "Invalid checkpoint for {id}"
    );
    Ok(result)
}

fn tail(value: &[u8], count: usize) -> String {
    let text = String::from_utf8_lossy(value);
    let offset = text
        .char_indices()
        .nth(text.chars().count().saturating_sub(count))
        .map_or(text.len(), |(offset, _)| offset);
    text[offset..].trim().to_string()
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8(git_io(root, args, None, None)?)?
        .trim_end()
        .to_owned())
}

fn input_file(input: &[u8]) -> Result<File> {
    let mut file = tempfile::tempfile()?;
    file.write_all(input)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

fn git_io(
    root: &Path,
    args: &[&str],
    index: Option<&Path>,
    input: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let mut command = Command::new("git");
    command.current_dir(root).args(args);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    if let Some(input) = input {
        command.stdin(input_file(input)?);
    }
    let output = command.output()?;
    ensure!(
        output.status.success(),
        "Git failed: {}",
        tail(&output.stderr, 500)
    );
    ensure!(
        output.stdout.len() <= 32 * 1024 * 1024,
        "Git output too large"
    );
    Ok(output.stdout)
}

pub(super) fn fingerprint(root: &Path) -> Result<String> {
    let head = git(root, &["rev-parse", "HEAD"])?;
    let delimited = git_io(
        root,
        &[
            "ls-files",
            "-z",
            "--modified",
            "--others",
            "--exclude-standard",
        ],
        None,
        None,
    )?;
    let mut paths: Vec<_> = std::str::from_utf8(&delimited)?
        .split('\0')
        .filter(|name| !name.is_empty())
        .collect();
    paths.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut sum = Sha256::new();
    sum.update(head);
    sum.update(git(root, &["diff", "--cached", "--raw", "--no-abbrev"])?);
    for name in paths {
        let path = root.join(name);
        let metadata = stat(&path)?;
        sum.update(serde_json::to_vec(&json!([
            name,
            metadata.as_ref().map(MetadataExt::mode),
            metadata.as_ref().map(MetadataExt::size),
        ]))?);
        if metadata.as_ref().is_some_and(fs::Metadata::is_file) {
            sum.update(fs::read(&path)?);
        } else if metadata.is_some_and(|metadata| metadata.is_symlink()) {
            sum.update(fs::read_link(&path)?.to_string_lossy().as_bytes());
        }
    }
    Ok(format!("{:x}", sum.finalize()))
}

pub(super) fn identity(root: &Path) -> Result<String> {
    let common = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .and_then(|path| Ok(PathBuf::from(path).canonicalize()?))
    .unwrap_or_else(|_| root.to_owned());
    let metadata = fs::symlink_metadata(&common)?;
    // Node rounds the seconds and nanoseconds as separate operands.
    let birth = metadata
        .created()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |duration| {
            duration.as_secs() as f64 * 1000.0 + f64::from(duration.subsec_nanos()) / 1_000_000.0
        });
    let birthtime = if birth.fract() == 0.0 {
        json!(birth as u64)
    } else {
        json!(birth)
    };
    Ok(digest(&serde_json::to_string(&json!([
        root,
        common,
        metadata.dev(),
        metadata.ino(),
        birthtime,
    ]))?))
}

pub(super) fn native(root: &Path) -> Result<bool> {
    Ok(!read(root, NATIVE_MANIFEST)?.is_empty() && !read(root, NATIVE_RUNNER)?.is_empty())
}

pub(super) fn project(root: &Path) -> Result<Value> {
    let (text, items) = crate::roadmap::workspace_items(root)?;
    let mut checkpoints = Map::new();
    for id in crate::roadmap::task_ids(root)? {
        checkpoints.insert(id.clone(), task_file(root, &id)?);
    }
    let info = read(root, ".agents/VERSION")?;
    let mut version = info.trim().to_owned();
    if version.is_empty() {
        let raw = read(root, "package.json")?;
        let info = if raw.is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)?
        };
        version = info["version"].as_str().unwrap_or("unknown").to_owned();
    }
    static LEGACY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^0\.(3\.1|[45678]\.\d+)$").unwrap());
    static NATIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0\.(9|10)\.\d+$").unwrap());
    let mut warning = "";
    let compatible = (NATIVE.is_match(&version) && native(root)?)
        || (LEGACY.is_match(&version) && !read(root, JS_RUNNER)?.is_empty());
    if !compatible {
        warning = "Unsupported Broccoli version. Viewing only.";
    }
    let top = git(root, &["rev-parse", "--show-toplevel"])
        .and_then(|path| Ok(PathBuf::from(path).canonicalize()?));
    if !top.is_ok_and(|path| path == root)
        || !git(root, &["rev-parse", "HEAD"]).is_ok_and(|head| !head.is_empty())
    {
        warning = "Use the root of a Git checkout with a commit to start work.";
    }
    if stat(&root.join(".work"))?.is_some_and(|metadata| !metadata.is_dir()) {
        warning = "Unsafe workflow directory.";
    }
    let tree = if warning.is_empty() {
        fingerprint(root)?
    } else {
        String::new()
    };
    let stamp = digest(&serde_json::to_string(&json!([
        text,
        checkpoints.iter().collect::<Vec<_>>(),
        tree,
    ]))?);
    Ok(json!({
        "items": items, "checkpoints": checkpoints, "version": version,
        "warning": warning, "stamp": stamp, "tree": tree,
    }))
}

pub(super) fn replace_brief(root: &Path, id: &str, expected: &str, next: &str) -> Result<String> {
    crate::roadmap::workspace_replace(root, id, expected, next)
}

fn runner(root: &Path, action: &str, id: &str, args: &[&str]) -> Result<Command> {
    let is_native = native(root)?;
    let mut command;
    if is_native {
        command = Command::new("sh");
        command.args([NATIVE_RUNNER, "workflow"]);
        command
            .env_remove("BROCCOLI_USE_JS")
            .env("BROCCOLI_NATIVE_ONLY", "1");
    } else {
        command = Command::new("node");
        command.arg(JS_RUNNER);
    }
    command.current_dir(root).args([action, id]).args(args);
    if action == "start" && (is_native || read(root, JS_RUNNER)?.contains("--worktree")) {
        command.args(["--worktree", "off"]);
    }
    Ok(command)
}

fn run_workflow(
    mut command: Command,
    limit: Option<Duration>,
    error_tail: usize,
    fallback: &str,
) -> Result<()> {
    use std::os::unix::process::CommandExt;
    command.stdin(Stdio::null());
    let mut error_log = tempfile::tempfile()?;
    command
        .stdout(error_log.try_clone()?)
        .stderr(error_log.try_clone()?);
    command.process_group(0);
    let mut child = command.spawn().with_context(|| fallback.to_owned())?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if limit.is_some_and(|limit| started.elapsed() > limit) {
            if let Ok(group) = libc::pid_t::try_from(child.id()) {
                // This child leads a private process group.
                unsafe { libc::killpg(group, libc::SIGKILL) };
            }
            child.wait()?;
            anyhow::bail!("{fallback}: timed out");
        }
        thread::sleep(Duration::from_millis(15));
    };
    if !status.success() {
        let offset = error_log
            .metadata()?
            .len()
            .saturating_sub(error_tail as u64 * 4);
        error_log.seek(SeekFrom::Start(offset))?;
        let mut bytes = Vec::new();
        error_log.read_to_end(&mut bytes)?;
        let message = tail(&bytes, error_tail);
        anyhow::bail!(
            "{}",
            if message.is_empty() {
                fallback
            } else {
                &message
            }
        );
    }
    Ok(())
}

pub(super) fn workflow(root: &Path, action: &str, id: &str, args: &[&str]) -> Result<()> {
    // The first command in a fresh checkout may need to build its local runner.
    let limit = if native(root)? { 180 } else { 30 };
    run_workflow(
        runner(root, action, id, args)?,
        Some(Duration::from_secs(limit)),
        500,
        "Workflow command failed",
    )
}

pub(super) fn verify(root: &Path, id: &str, ds: Option<&str>) -> Result<()> {
    let mut args = vec!["Requested from the optional workspace"];
    if let Some(ds) = ds.filter(|value| !value.is_empty()) {
        args.extend(["--ds", ds]);
    }
    run_workflow(
        runner(root, "verify", id, &args)?,
        None,
        2000,
        "Verification failed",
    )
}

pub(super) fn report(root: &Path, id: &str) -> Result<Value> {
    task_path(root, id)?;
    let value = read(root, format!(".work/reports/{id}/report.md"))?;
    Ok(json!(value.chars().take(16_000).collect::<String>()))
}

pub(super) fn clean_base(root: &Path) -> Result<()> {
    ensure!(
        git(root, &["status", "--porcelain"])?.is_empty(),
        "Parallel work requires a clean, committed base."
    );
    git(root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    ensure!(
        fs::symlink_metadata(path)?.is_dir() && path.canonicalize()? == path,
        "Unsafe directory: {}",
        path.display()
    );
    Ok(())
}

fn copy_dependency(source: &Path, destination: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    if metadata.is_dir() {
        fs::create_dir(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_dependency(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else if metadata.is_file() {
        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?;
        io::copy(&mut File::open(source)?, &mut target)?;
        fs::set_permissions(destination, metadata.permissions())?;
    } else if metadata.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(source)?, destination)?;
    }
    Ok(())
}

pub(super) fn isolate(root: &Path, path: &Path) -> Result<String> {
    let base = git(root, &["rev-parse", "HEAD"])?;
    private_dir(path.parent().context("Missing worker directory")?)?;
    git(
        root,
        &[
            "worktree",
            "add",
            "--detach",
            &path.to_string_lossy(),
            &base,
        ],
    )?;
    let patch = changes(root, Some(&base))?;
    if !patch.trim().is_empty() {
        git_io(path, &["apply", "-"], None, Some(patch.as_bytes()))?;
    }
    let roadmap = read(root, "ROADMAP.md")?;
    read(path, "ROADMAP.md")?;
    fs::write(path.join("ROADMAP.md"), roadmap)?;
    for name in ["yaml", "smol-toml"] {
        let source = root.join("node_modules").join(name);
        if source.exists() {
            let directory = path.join("node_modules");
            private_dir(&directory)?;
            copy_dependency(&source.canonicalize()?, &directory.join(name))?;
        }
    }
    Ok(String::from_utf8(git_io(
        root,
        &["write-tree"],
        Some(&root.join(PRIVATE_INDEX)),
        None,
    )?)?
    .trim_end()
    .to_owned())
}

pub(super) fn changes(root: &Path, base: Option<&str>) -> Result<String> {
    let base = base.unwrap_or("HEAD");
    let index = root.join(PRIVATE_INDEX);
    private_dir(index.parent().context("Missing private index directory")?)?;
    ensure!(
        stat(&index)?.is_none_or(|metadata| metadata.is_file()),
        "Unsafe private index"
    );
    git_io(root, &["read-tree", base], Some(&index), None)?;
    git(root, &["check-ignore", PRIVATE_INDEX])?;
    git_io(
        root,
        &["add", "-A", "--", ".", ":!ROADMAP.md"],
        Some(&index),
        None,
    )?;
    Ok(String::from_utf8(git_io(
        root,
        &[
            "diff",
            "--cached",
            "--no-ext-diff",
            "--binary",
            base,
            "--",
            ".",
            ":!ROADMAP.md",
        ],
        Some(&index),
        None,
    )?)?)
}

pub(super) fn integrate(root: &Path, work: &Path, id: &str, base: &str) -> Result<()> {
    let target = task_path(root, id)?;
    ensure!(
        stat(&target)?.is_none(),
        "A manual workflow already owns this goal."
    );
    let source = task_file(work, id)?;
    ensure!(
        source["stage"] == "verify" && source["status"] == "active",
        "Candidate must reach verification first."
    );
    let patch = changes(work, Some(base))?;
    ensure!(
        !patch.trim().is_empty(),
        "The worker has no changes to integrate."
    );
    git_io(
        root,
        &["apply", "--check", "-"],
        None,
        Some(patch.as_bytes()),
    )?;
    private_dir(target.parent().context("Missing workflow directory")?)?;
    let checkpoint = read(work, task_path(work, id)?)?;
    git_io(root, &["apply", "-"], None, Some(patch.as_bytes()))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    file.write_all(checkpoint.as_bytes())?;
    workflow(
        root,
        "back",
        id,
        &[
            "verify",
            "Recheck the integrated candidate on its current base",
        ],
    )
}

#[cfg(test)]
mod tests;
