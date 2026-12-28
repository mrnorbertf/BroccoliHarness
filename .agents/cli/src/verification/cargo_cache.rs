use super::{Check, Environment};
use anyhow::Result;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[cfg(unix)]
pub(super) use unix::run;

#[cfg(not(unix))]
pub(super) fn run(
    _source: &Path,
    _candidate: &Path,
    env: &Environment,
    _state: &Value,
    _versions: &BTreeMap<String, String>,
    operation: impl FnOnce(&Environment) -> Result<Check>,
) -> Result<Check> {
    operation(env)
}

#[cfg(unix)]
mod unix {
    use super::*;
    use anyhow::{Context, ensure};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::{
        env,
        ffi::{CString, OsStr, OsString},
        fs::{self, Metadata, OpenOptions},
        io::{self, Read, Write},
        os::unix::{
            ffi::OsStrExt,
            fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        },
        path::PathBuf,
        process::Stdio,
    };

    const CACHE: &str = "target/broccoli-verify";

    fn optional_stat(path: &Path) -> Result<Option<Metadata>> {
        match fs::symlink_metadata(path) {
            Ok(metadata) => Ok(Some(metadata)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn access(path: &Path, flags: libc::c_int) -> Result<()> {
        let name = CString::new(path.as_os_str().as_bytes())?;
        // The NUL-terminated path lives through this syscall.
        let result = unsafe { libc::access(name.as_ptr(), flags) };
        if result == -1 {
            return Err(io::Error::last_os_error().into());
        }
        Ok(())
    }

    fn check_directory(path: &Path) -> Result<()> {
        let metadata = fs::symlink_metadata(path)?;
        // getuid has no arguments and does not retain any external state.
        let uid = unsafe { libc::getuid() };
        ensure!(
            metadata.is_dir() && metadata.uid() == uid && metadata.mode() & 0o022 == 0,
            "Unsafe Cargo directory"
        );
        access(path, libc::R_OK | libc::W_OK | libc::X_OK)
    }

    fn directory(path: &Path) -> Result<()> {
        match fs::DirBuilder::new().mode(0o700).create(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
        check_directory(path)
    }

    fn path_text(path: &Path) -> Result<&str> {
        path.to_str().context("Invalid Cargo path")
    }

    fn checksum(root: &Path) -> Result<String> {
        let mut hash = Sha256::new();
        let mut paths = vec![root.to_owned()];
        while let Some(path) = paths.pop() {
            let stat = fs::symlink_metadata(&path)?;
            let ctime = i128::from(stat.ctime()) * 1_000_000_000 + i128::from(stat.ctime_nsec());
            let mtime = i128::from(stat.mtime()) * 1_000_000_000 + i128::from(stat.mtime_nsec());
            let record = [
                path_text(&path)?.to_owned(),
                stat.ino().to_string(),
                stat.mode().to_string(),
                stat.size().to_string(),
                ctime.to_string(),
                mtime.to_string(),
            ];
            hash.update(serde_json::to_vec(&record)?);
            if stat.is_dir() {
                access(&path, libc::R_OK | libc::W_OK | libc::X_OK)?;
                let mut children = Vec::new();
                for entry in fs::read_dir(&path)? {
                    let entry = entry?;
                    let name = entry
                        .file_name()
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("Invalid Cargo path"))?;
                    children.push((name, entry.path()));
                }
                children.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
                paths.extend(children.into_iter().rev().map(|(_, path)| path));
            } else if stat.is_file() {
                access(&path, libc::R_OK | libc::W_OK)?;
            } else {
                anyhow::bail!("Unexpected Cargo entry");
            }
        }
        Ok(format!("{:x}", hash.finalize()))
    }

    fn platform() -> &'static str {
        match env::consts::OS {
            "macos" => "darwin",
            "windows" => "win32",
            "solaris" | "illumos" => "sunos",
            os => os,
        }
    }

    fn architecture() -> &'static str {
        match env::consts::ARCH {
            "x86" => "ia32",
            "x86_64" => "x64",
            "aarch64" => "arm64",
            "powerpc" => "ppc",
            "powerpc64" => "ppc64",
            arch => arch,
        }
    }

    fn env_text<'a>(env: &'a Environment, key: &str) -> Result<Option<&'a str>> {
        env.get(OsStr::new(key))
            .map(|value| value.to_str().context("Invalid Cargo environment"))
            .transpose()
    }

    fn cache_root(
        source: &Path,
        candidate: &Path,
        env: &Environment,
        state: &Value,
        versions: &BTreeMap<String, String>,
    ) -> Result<PathBuf> {
        let ignored = super::super::check_command(source, "git", env)
            .args(["check-ignore", "-q", &format!("{CACHE}/")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        ensure!(ignored.success(), "Unignored Cargo output");
        let key = json!([
            path_text(source)?,
            state["change"],
            state["verificationBase"],
            platform(),
            architecture(),
            versions.get("Cargo"),
            versions.get("rustc"),
            env_text(env, "RUSTFLAGS")?,
            env_text(env, "CARGO_ENCODED_RUSTFLAGS")?,
            env_text(env, "CARGO_BUILD_TARGET")?,
            env_text(env, "RUSTUP_TOOLCHAIN")?,
        ]);
        let mut hash = Sha256::new();
        hash.update(serde_json::to_vec(&key)?);
        for name in [
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain",
            "rust-toolchain.toml",
            ".cargo/config",
            ".cargo/config.toml",
        ] {
            let path = candidate.join(name);
            let stat = optional_stat(&path)?;
            if !name.starts_with("Cargo.") && stat.is_none() {
                continue;
            }
            ensure!(
                stat.is_some_and(|stat| stat.is_file()),
                "Unsafe Cargo input"
            );
            hash.update(name);
            hash.update(fs::read(path)?);
        }
        directory(&source.join("target"))?;
        let cache = source.join(CACHE);
        directory(&cache)?;
        let root = cache.join(format!("{:x}", hash.finalize()));
        directory(&root)?;
        Ok(root)
    }

    fn previous_output(root: &Path, seal: &Path) -> Result<Option<PathBuf>> {
        let Some(stat) = optional_stat(seal)? else {
            return Ok(None);
        };
        ensure!(stat.is_file(), "Unsafe Cargo inventory");
        let mut bytes = Vec::new();
        if stat.len() < 256 {
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(seal)?;
            ensure!(file.metadata()?.is_file(), "Unsafe Cargo inventory");
            file.take(256).read_to_end(&mut bytes)?;
        }
        fs::remove_file(seal)?;
        let text = std::str::from_utf8(&bytes).unwrap_or_default();
        let Some((directory, digest)) = text.split_once(' ') else {
            return Ok(None);
        };
        if !directory.strip_prefix("build-").is_some_and(|suffix| {
            suffix.len() == 6 && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
        }) || digest.len() != 64
            || !digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Ok(None);
        }
        let output = root.join(directory);
        if check_directory(&output).is_ok()
            && checksum(&output).is_ok_and(|actual| actual == digest)
        {
            Ok(Some(output))
        } else {
            Ok(None)
        }
    }

    struct Lock(PathBuf);

    impl Drop for Lock {
        fn drop(&mut self) {
            if fs::remove_dir(&self.0).is_err() {
                println!("Cargo artifacts: could not release cache");
            }
        }
    }

    fn seal_output(output: &Path, seal: &Path) -> Result<()> {
        if fs::read_dir(output)?.next().transpose()?.is_none() {
            return Ok(());
        }
        let base = output
            .file_name()
            .and_then(OsStr::to_str)
            .context("Invalid Cargo output")?;
        let checksum = checksum(output)?;
        write!(
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(seal)?,
            "{base} {checksum}"
        )?;
        Ok(())
    }

    pub(in crate::verification) fn run(
        source: &Path,
        candidate: &Path,
        env: &Environment,
        state: &Value,
        versions: &BTreeMap<String, String>,
        operation: impl FnOnce(&Environment) -> Result<Check>,
    ) -> Result<Check> {
        let env_set = |key| {
            env.get(OsStr::new(key))
                .is_some_and(|value| !value.is_empty())
        };
        let release = state["change"].as_str().is_none_or(|change| {
            change.is_empty() || change == "release" || change.starts_with("release-")
        }) || state["roles"]
            .as_array()
            .is_some_and(|roles| roles.iter().any(|role| role == "release"));
        if env
            .get(OsStr::new("BROCCOLI_CARGO_CACHE"))
            .is_none_or(|flag| flag != "1")
            || env_set("CI")
            || env_set("CARGO_TARGET_DIR")
            || env_set("CARGO_BUILD_TARGET_DIR")
            || versions.get("Cargo").is_none_or(String::is_empty)
            || versions.get("rustc").is_none_or(String::is_empty)
            || release
        {
            return operation(env);
        }

        let mut lock = None;
        let setup = (|| -> Result<(PathBuf, PathBuf)> {
            let root = cache_root(source, candidate, env, state, versions)?;
            let busy = root.join("busy");
            fs::create_dir(&busy)?;
            lock = Some(Lock(busy));
            let seal = root.join("inventory");
            let previous = previous_output(&root, &seal)?;
            let output = if let Some(previous) = previous {
                println!("Cargo artifacts: warm");
                previous
            } else {
                let output = tempfile::Builder::new()
                    .prefix("build-")
                    .tempdir_in(&root)?
                    .keep();
                println!("Cargo artifacts: cold");
                output
            };
            Ok((output, seal))
        })();
        let Ok((output, seal)) = setup else {
            println!("Cargo artifacts: unavailable, using isolated build");
            return operation(env);
        };
        let mut cached_env = env.clone();
        cached_env.insert(
            OsString::from("CARGO_TARGET_DIR"),
            output.clone().into_os_string(),
        );
        let result = operation(&cached_env)?;
        if (result.kind == "passed" || result.kind == "failed" && result.status.is_some())
            && seal_output(&output, &seal).is_err()
        {
            println!("Cargo artifacts: could not save inventory");
        }
        drop(lock);
        Ok(result)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use anyhow::Context;
    use serde_json::json;
    use std::{env, ffi::OsStr, fs, path::PathBuf};
    use tempfile::tempdir;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        environment: Environment,
        state: Value,
        versions: BTreeMap<String, String>,
    }

    fn fixture() -> Result<Fixture> {
        let dir = tempdir()?;
        let root = dir.path().canonicalize()?;
        super::super::required_git(&root, &["init", "-q"])?;
        fs::write(root.join(".gitignore"), "target/\n")?;
        fs::write(root.join("Cargo.toml"), "[workspace]")?;
        fs::write(root.join("Cargo.lock"), "# lock")?;
        let environment = [
            ("BROCCOLI_CARGO_CACHE".into(), "1".into()),
            ("PATH".into(), env::var_os("PATH").unwrap_or_default()),
        ]
        .into();
        let state = json!({"change":"cache"});
        let versions = [("Cargo".into(), "1".into()), ("rustc".into(), "1".into())].into();
        Ok(Fixture {
            _dir: dir,
            root,
            environment,
            state,
            versions,
        })
    }

    fn build(
        root: &Path,
        environment: &Environment,
        state: &Value,
        versions: &BTreeMap<String, String>,
        kind: &'static str,
        status: Option<i32>,
    ) -> Result<Option<PathBuf>> {
        let mut output = None;
        run(root, root, environment, state, versions, |env| {
            output = env.get(OsStr::new("CARGO_TARGET_DIR")).map(PathBuf::from);
            if let Some(output) = &output
                && output.is_absolute()
            {
                fs::write(output.join("artifact"), "compiled")?;
            }
            Ok(Check::new(kind, status, true, ""))
        })?;
        Ok(output)
    }

    #[test]
    fn sealed_failed_assertions_warm_the_next_run_but_revision_drift_does_not() -> Result<()> {
        let Fixture {
            _dir,
            root,
            environment,
            state,
            versions,
        } = fixture()?;
        let initial = build(&root, &environment, &state, &versions, "failed", Some(7))?
            .context("missing output")?;
        let warm = build(&root, &environment, &state, &versions, "changed", None)?
            .context("missing output")?;
        assert_eq!(warm, initial);
        let cold = build(&root, &environment, &state, &versions, "passed", Some(0))?
            .context("missing output")?;
        assert_ne!(cold, warm);
        Ok(())
    }

    #[test]
    fn different_tasks_toolchains_and_lockfiles_cannot_reuse_an_artifact() -> Result<()> {
        let Fixture {
            _dir,
            root,
            environment,
            state,
            versions,
        } = fixture()?;
        let first = build(&root, &environment, &state, &versions, "passed", Some(0))?;
        let warm = build(&root, &environment, &state, &versions, "passed", Some(0))?;
        assert_eq!(warm, first);
        let different_task = build(
            &root,
            &environment,
            &json!({"change":"other"}),
            &versions,
            "passed",
            Some(0),
        )?;
        assert_ne!(different_task, warm);
        let mut other_version = versions.clone();
        other_version.insert("rustc".into(), "2".into());
        let different_toolchain = build(
            &root,
            &environment,
            &state,
            &other_version,
            "passed",
            Some(0),
        )?;
        assert_ne!(different_toolchain, warm);

        fs::write(root.join("Cargo.lock"), "# altered lock")?;
        let different_lockfile = build(&root, &environment, &state, &versions, "passed", Some(0))?;
        assert_ne!(different_lockfile, warm);
        Ok(())
    }

    #[test]
    fn concurrent_locks_and_explicit_output_flags_keep_builds_isolated() -> Result<()> {
        let Fixture {
            _dir,
            root,
            environment,
            state,
            versions,
        } = fixture()?;
        for (name, value) in [
            ("CI", "false"),
            ("CARGO_TARGET_DIR", "explicit"),
            ("CARGO_BUILD_TARGET_DIR", "explicit"),
        ] {
            let mut overridden = environment.clone();
            overridden.insert(name.into(), value.into());
            let output = build(&root, &overridden, &state, &versions, "passed", Some(0))?;
            let expected = (name == "CARGO_TARGET_DIR").then(|| PathBuf::from("explicit"));
            assert_eq!(output, expected);
        }
        let release = json!({"change":"cache","roles":["release"]});
        assert!(build(&root, &environment, &release, &versions, "passed", Some(0))?.is_none());
        run(&root, &root, &environment, &state, &versions, |env| {
            assert!(env.contains_key(OsStr::new("CARGO_TARGET_DIR")));
            assert!(build(&root, &environment, &state, &versions, "passed", Some(0))?.is_none());
            Ok(Check::new("passed", Some(0), true, ""))
        })?;
        assert!(build(&root, &environment, &state, &versions, "passed", Some(0))?.is_some());
        Ok(())
    }

    #[test]
    fn tampering_is_rebuilt_and_redirected_cache_directories_are_refused() -> Result<()> {
        use std::os::unix::fs::symlink;
        let Fixture {
            _dir,
            root,
            environment,
            state,
            versions,
        } = fixture()?;
        let first = build(&root, &environment, &state, &versions, "passed", Some(0))?
            .context("missing output")?;
        fs::rename(first.join("artifact"), first.join("removed"))?;
        fs::write(first.join("artifact"), "tampered")?;
        let recovered = build(&root, &environment, &state, &versions, "passed", Some(0))?
            .context("missing output")?;
        assert_ne!(recovered, first);
        let dir = root.join("target/broccoli-verify");
        fs::remove_dir_all(&dir)?;
        let elsewhere = tempdir()?;
        symlink(elsewhere.path(), dir)?;
        assert!(build(&root, &environment, &state, &versions, "passed", Some(0))?.is_none());
        assert_eq!(fs::read_dir(elsewhere.path())?.count(), 0);
        Ok(())
    }
}
