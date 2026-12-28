use std::{
    collections::BTreeSet,
    fs::{self, FileType},
    io::ErrorKind,
    path::{Path, PathBuf},
};

const SOURCE_ROOTS: &[&str] = &[
    "apps/backend",
    "apps/cli",
    "cli",
    "crates",
    "tools",
    "scripts",
    "xtask",
    "quality",
    "gates",
];
const SOURCE_EXTENSIONS: &[&str] = &[
    "js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "py", "rb", "php", "pl", "sh", "bash",
    "zsh", "ps1", "go", "java", "kt", "swift", "c", "cc", "cpp", "cs", "scala", "lua", "ex", "exs",
];
const EXCEPTIONS: &str = "docs/rust-exceptions.tsv";

// Check each component before opening a policy root or the exception file.
fn path_type(root: &Path, relative: &Path) -> Result<Option<FileType>, String> {
    let mut current = PathBuf::new();
    let mut kind = None;
    for component in relative.components() {
        current.push(component);
        match fs::symlink_metadata(root.join(&current)) {
            Ok(metadata) if metadata.is_symlink() => {
                return Err(format!("{} is a symbolic link", current.display()));
            }
            Ok(metadata) => kind = Some(metadata.file_type()),
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("Cannot inspect {}: {err}", current.display())),
        }
    }
    Ok(kind)
}

fn is_covered_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            SOURCE_EXTENSIONS
                .iter()
                .any(|source| ext.eq_ignore_ascii_case(source))
        })
}

fn covered_sources(root: &Path, issues: &mut Vec<String>) -> BTreeSet<PathBuf> {
    let mut pending = Vec::new();
    let mut sources = BTreeSet::new();
    for directory in SOURCE_ROOTS.iter().map(Path::new) {
        match path_type(root, directory) {
            Ok(Some(kind)) if kind.is_dir() => pending.push(directory.to_owned()),
            Ok(Some(_)) => issues.push(format!("{} is not a directory", directory.display())),
            Ok(None) => {}
            Err(issue) => issues.push(issue),
        }
    }
    while let Some(directory) = pending.pop() {
        let entries = match fs::read_dir(root.join(&directory)) {
            Ok(entries) => entries,
            Err(err) => {
                issues.push(format!("Cannot read {}: {err}", directory.display()));
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(err) => {
                    issues.push(format!(
                        "Cannot read entry under {}: {err}",
                        directory.display()
                    ));
                    continue;
                }
            };
            let name = entry.file_name();
            let path = directory.join(&name);
            match entry.file_type() {
                Ok(kind) if kind.is_symlink() => {
                    issues.push(format!("{} is a symbolic link", path.display()));
                }
                Ok(kind) if kind.is_dir() => {
                    if !matches!(name.to_str(), Some(".git" | "target" | "node_modules")) {
                        pending.push(path);
                    }
                }
                Ok(kind) if kind.is_file() && is_covered_source(&path) => {
                    sources.insert(path);
                }
                Ok(_) => {}
                Err(err) => issues.push(format!("Cannot inspect {}: {err}", path.display())),
            }
        }
    }
    sources
}

fn exception_path(line: &str) -> Option<&Path> {
    let (path, reason) = line.split_once('\t')?;
    if reason.trim().is_empty()
        || reason.contains('\t')
        || path.contains(['\\', ':', '*', '?', '[', ']', '{', '}'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    Some(Path::new(path))
}

fn apply_exceptions(root: &Path, sources: &mut BTreeSet<PathBuf>, issues: &mut Vec<String>) {
    let file = Path::new(EXCEPTIONS);
    match path_type(root, file) {
        Ok(None) => return,
        Ok(Some(kind)) if kind.is_file() => {}
        Ok(Some(_)) => {
            issues.push(format!("{EXCEPTIONS} is not a regular file"));
            return;
        }
        Err(issue) => {
            issues.push(issue);
            return;
        }
    }
    let contents = match fs::read_to_string(root.join(file)) {
        Ok(contents) => contents,
        Err(err) => {
            issues.push(format!("Cannot read {EXCEPTIONS}: {err}"));
            return;
        }
    };
    let mut seen = BTreeSet::new();
    for (index, line) in contents.lines().enumerate() {
        let issue = match exception_path(line) {
            Some(path) if !seen.insert(path) => format!("duplicate path {}", path.display()),
            Some(path) if !sources.remove(path) => {
                format!(
                    "{} does not name a covered non-Rust source file",
                    path.display()
                )
            }
            Some(_) => continue,
            None => "expected an exact repository-relative path, a tab, and a reason".to_owned(),
        };
        issues.push(format!("{EXCEPTIONS}:{}: {issue}", index + 1));
    }
}

#[test]
fn rust_first_policy() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest
        .parent()
        .and_then(Path::parent)
        .expect("apps/backend must be two levels below the project root");
    let mut issues = Vec::new();
    let mut sources = covered_sources(root, &mut issues);
    apply_exceptions(root, &mut sources, &mut issues);
    issues.extend(
        sources
            .iter()
            .map(|path| format!("Non-Rust source requires an exception: {}", path.display())),
    );
    issues.sort_unstable();
    issues.dedup();
    assert!(
        issues.is_empty(),
        "Rust-first policy failed. Use Rust or add an exact path and reason to {EXCEPTIONS}. Correct invalid exceptions and fix unreadable or linked paths.\n{}",
        issues.join("\n"),
    );
}
