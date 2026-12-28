use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

use anyhow::Result;
use regex::Regex;
use serde_json::Value;

use crate::adopted::{self, FILE as ADOPTION};
const NODE: Version = Version(24, 18, 0);
const PNPM: Version = Version(11, 25, 0);
const RUST: Version = Version(1, 98, 0);
const RUST_HINT: &str =
    "Install Rust with rustup, select the project toolchain and add Cargo's bin directory to PATH.";
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_PROBE_OUTPUT: u64 = 1024 * 1024;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Version(u64, u64, u64);

impl Version {
    fn parse(output: &str) -> Option<Self> {
        static VERSION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:(?:cargo|rustc)\s+|v)?([0-9]+)\.([0-9]+)\.([0-9]+)(?:\s|$)")
                .expect("static expression")
        });
        let m = VERSION.captures(output.trim())?;
        Some(Self(
            m[1].parse().ok()?,
            m[2].parse().ok()?,
            m[3].parse().ok()?,
        ))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

pub(crate) fn adopted_checks(root: &Path) -> Result<Option<Vec<Vec<String>>>> {
    let Some(mut profile) = adopted::read(root)? else {
        return Ok(None);
    };
    Ok(Some(serde_json::from_value(profile["checks"].take())?))
}

struct Environment {
    path: Option<OsString>,
    cargo_bin: PathBuf,
}

impl Environment {
    fn current() -> Self {
        let cargo_home = env::var_os("CARGO_HOME")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::home_dir().map(|home| home.join(".cargo")))
            .unwrap_or_else(|| PathBuf::from(".cargo"));
        Self {
            path: env::var_os("PATH"),
            cargo_bin: cargo_home.join("bin"),
        }
    }

    fn command(&self, root: &Path, tool: &str) -> Command {
        let mut cmd = Command::new(tool);
        if let Some(path) = &self.path {
            cmd.env("PATH", path);
        } else {
            cmd.env_remove("PATH");
        }
        cmd.current_dir(root);
        cmd
    }

    fn path_with_cargo(&self) -> Result<OsString> {
        let path = self
            .path
            .as_ref()
            .filter(|path| !path.is_empty())
            .map(OsString::as_os_str);
        let mut paths: Vec<PathBuf> = path.into_iter().flat_map(env::split_paths).collect();
        paths.push(self.cargo_bin.clone());
        Ok(env::join_paths(paths)?)
    }
}

enum Probe {
    Output(String),
    Missing,
    Failed,
}

impl Probe {
    fn version(&self) -> Option<Version> {
        match self {
            Self::Output(output) => Version::parse(output),
            _ => None,
        }
    }
}

fn probe(environment: &Environment, root: &Path, tool: &str) -> Probe {
    match probe_output(environment, root, tool) {
        Ok(Probe::Output(output)) => Probe::Output(output),
        Ok(Probe::Missing) => Probe::Missing,
        _ => Probe::Failed,
    }
}

fn probe_output(environment: &Environment, root: &Path, tool: &str) -> io::Result<Probe> {
    // A bounded temp file lets a probe exit even when a tool writes more than a pipe holds.
    let mut stdout = tempfile::tempfile()?;
    let mut child = match environment
        .command(root, tool)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(File::try_clone(&stdout)?)
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Probe::Missing),
        Err(error) => return Err(error),
    };
    let started = Instant::now();
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status.success()),
            Ok(None)
                if started.elapsed() < PROBE_TIMEOUT
                    && stdout
                        .metadata()
                        .is_ok_and(|meta| meta.len() <= MAX_PROBE_OUTPUT) =>
            {
                thread::sleep(Duration::from_millis(5));
            }
            Ok(None) => break Ok(false),
            Err(error) => break Err(error),
        }
    };
    // Reap a timed-out tool and clean up after unexpected wait failures.
    if !matches!(result, Ok(true)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    if !result? {
        return Ok(Probe::Failed);
    }
    stdout.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    stdout.take(MAX_PROBE_OUTPUT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PROBE_OUTPUT {
        return Ok(Probe::Failed);
    }
    Ok(Probe::Output(String::from_utf8_lossy(&bytes).into_owned()))
}

#[derive(Default)]
struct Check {
    problems: Vec<String>,
    use_npm: bool,
    versions: BTreeMap<String, String>,
}

impl Check {
    fn version(
        &mut self,
        tool: &str,
        actual: Option<Version>,
        required: Version,
        hint: &str,
        pinned: bool,
    ) {
        if let Some(version) = actual {
            self.versions.insert(tool.to_owned(), version.to_string());
        }
        let suitable = actual.is_some_and(|version| {
            if pinned {
                version == required
            } else {
                version >= required
            }
        });
        if !suitable {
            let need = if pinned {
                required.to_string()
            } else {
                format!("{required} or newer")
            };
            let found = actual.map_or_else(
                || " is missing or unavailable".into(),
                |actual| format!(" (found {actual})"),
            );
            self.problems
                .push(format!("{tool}{found}. Use {tool} {need}. {hint}"));
        }
    }
}

fn check(root: &Path, environment: &mut Environment) -> Result<Check> {
    static NPM_PIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^npm@([0-9]+\.[0-9]+\.[0-9]+)$").expect("static expression"));
    static NODE_LIMIT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|\s)<([0-9]+)$").expect("static expression"));
    let mut outcome = Check::default();
    let actual_node = probe(environment, root, "node").version();
    outcome.version(
        "Node",
        actual_node,
        NODE,
        "Activate the project version in your Node version manager.",
        false,
    );
    match adopted::read(root) {
        Ok(Some(profile)) => {
            let tool = adopted::tool(&profile);
            let has_checks = profile["checks"]
                .as_array()
                .is_some_and(|checks| !checks.is_empty());
            if !has_checks {
                outcome
                    .problems
                    .push(format!("No native checks configured in {ADOPTION}."));
            }
            if let Some(tool) = tool {
                if matches!(probe(environment, root, tool), Probe::Output(_)) {
                    outcome.use_npm = tool == "npm";
                } else {
                    outcome
                        .problems
                        .push(format!("{tool} is missing or unavailable."));
                }
            }
            return Ok(outcome);
        }
        Err(err) => {
            outcome.problems.push(err.to_string());
            return Ok(outcome);
        }
        Ok(None) => {}
    }
    let file = root.join("package.json");
    let pkg = if file.exists() {
        serde_json::from_slice::<Value>(&fs::read(file)?)?
    } else {
        Value::Null
    };
    if let Some(pin) = pkg["packageManager"]
        .as_str()
        .filter(|pin| pin.starts_with("npm@"))
    {
        if let Some(required) = NPM_PIN.captures(pin).and_then(|m| Version::parse(&m[1])) {
            let actual = probe(environment, root, "npm").version();
            outcome.use_npm = actual.is_some();
            outcome.version(
                "npm",
                actual,
                required,
                "Use the package manager pinned in package.json.",
                true,
            );
        } else {
            outcome
                .problems
                .push("Pin npm as npm@major.minor.patch in package.json.".into());
        }
        if let Some(engines) = pkg["engines"]["node"].as_str()
            && let Some(upper) = NODE_LIMIT
                .captures(engines)
                .and_then(|m| m[1].parse::<u64>().ok())
            && actual_node.is_some_and(|actual| actual.0 >= upper)
        {
            outcome
                .problems
                .push(format!("Use Node {engines} as declared in package.json."));
        }
        return Ok(outcome);
    }
    outcome.version(
        "pnpm",
        probe(environment, root, "pnpm").version(),
        PNPM,
        &format!("Install it with npm install --global pnpm@{PNPM}"),
        true,
    );
    let mut cargo = probe(environment, root, "cargo");
    let mut rustc = probe(environment, root, "rustc");
    if matches!(cargo, Probe::Missing) || matches!(rustc, Probe::Missing) {
        let augmented = environment.path_with_cargo()?;
        let original = environment.path.replace(augmented);
        if matches!(cargo, Probe::Missing) {
            cargo = probe(environment, root, "cargo");
        }
        if matches!(rustc, Probe::Missing) {
            rustc = probe(environment, root, "rustc");
        }
        if matches!(cargo, Probe::Missing) || matches!(rustc, Probe::Missing) {
            environment.path = original;
        }
    }
    outcome.version("Cargo", cargo.version(), RUST, RUST_HINT, false);
    outcome.version("rustc", rustc.version(), RUST, RUST_HINT, false);
    Ok(outcome)
}

pub(crate) struct VerificationEnvironment {
    pub path: Option<OsString>,
    pub problems: Vec<String>,
    pub versions: BTreeMap<String, String>,
}

pub(crate) fn verification_environment(root: &Path) -> Result<VerificationEnvironment> {
    let mut environment = Environment::current();
    let result = check(root, &mut environment)?;
    Ok(VerificationEnvironment {
        path: environment.path,
        problems: result.problems,
        versions: result.versions,
    })
}

pub fn run(args: &[String]) -> Result<u8> {
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z:-]*$").expect("static expression"));
    let script = match args {
        [] => None,
        [flag, script] if flag == "--run" && SCRIPT.is_match(script) => Some(script),
        _ => {
            eprintln!("Usage: node .agents/scripts/preflight.mjs [--run SCRIPT]");
            return Ok(1);
        }
    };
    let cwd = env::current_dir()?;
    let mut environment = Environment::current();
    let result = check(&cwd, &mut environment)?;
    if !result.problems.is_empty() {
        for problem in result.problems {
            eprintln!("{problem}");
        }
        return Ok(1);
    }
    println!("Toolchain preflight passed");
    io::stdout().flush()?;
    let Some(script) = script else { return Ok(0) };
    let manager = if result.use_npm { "npm" } else { "pnpm" };
    match environment
        .command(&cwd, manager)
        .args(["run", script])
        .status()
    {
        Ok(status) => Ok(status
            .code()
            .and_then(|code| code.try_into().ok())
            .unwrap_or(1)),
        Err(err) => {
            eprintln!("{err}");
            Ok(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_unapproved_or_duplicate_adopted_checks() {
        for profile in [
            json!({"version":1,"manager":"npm","checks":[["npm","install","test"]]}),
            json!({"version":1,"manager":"python","checks":[["python3","-m","pytest"],["python3","-m","pytest"]]}),
            json!({"version":1,"manager":"cargo","checks":[["cargo","test","--","bad"]]}),
            json!({"version":1,"manager":"none","checks":[["cargo","test"]]}),
        ] {
            assert!(adopted::parse(profile).is_err());
        }
        let profile = json!({"version":1,"manager":"python","checks":[["python3","-m","unittest","discover","-s","tests"]]});
        assert_eq!(
            adopted::tool(&adopted::parse(profile).expect("adoption")),
            Some("python3")
        );
    }

    #[cfg(unix)]
    #[test]
    fn cargo_fallback_applies_only_after_both_tools_are_present() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let fixture = tempfile::tempdir()?;
        let root = fixture.path();
        let bin = root.join("bin");
        let cargo = root.join("cargo");
        fs::create_dir(&bin)?;
        fs::create_dir(&cargo)?;
        let script = |path: PathBuf, version| -> Result<()> {
            fs::write(&path, format!("#!/bin/sh\necho '{version}'\n"))?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
            Ok(())
        };
        script(bin.join("node"), "v24.18.0")?;
        script(bin.join("pnpm"), "11.24.0")?;
        script(cargo.join("cargo"), "cargo 1.97.0")?;
        let path = Some(bin.as_os_str().into());
        let mut environment = Environment {
            path: path.clone(),
            cargo_bin: cargo.clone(),
        };
        let outcome = check(root, &mut environment)?;
        assert_eq!(outcome.problems.len(), 3);
        assert!(
            outcome.problems[0].contains("11.24.0") && outcome.problems[0].contains("npm install")
        );
        assert!(outcome.problems[1].contains("1.97.0") && outcome.problems[1].contains("rustup"));
        assert!(outcome.problems[2].starts_with("rustc is missing"));
        assert_eq!(environment.path, path);
        script(bin.join("pnpm"), "11.25.0")?;
        script(cargo.join("cargo"), "cargo 1.98.0")?;
        script(cargo.join("rustc"), "rustc 1.98.0")?;
        let outcome = check(root, &mut environment)?;
        assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
        assert_eq!(environment.path, Some(env::join_paths([bin, cargo])?));
        Ok(())
    }
}
