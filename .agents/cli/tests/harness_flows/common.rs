use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::{TempDir, tempdir};

pub fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

// Direct cargo test uses the binary Cargo built for this target. Standard
// Harness CI has already compiled the release CLI from the same checkout.
pub fn binary() -> &'static str {
    if std::env::var_os("BROCCOLI_TEST_RELEASE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/broccoli-cli/release/broccoli"
        )
    } else {
        env!("CARGO_BIN_EXE_broccoli")
    }
}

pub fn checked(cmd: &mut Command, expected: i32) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(expected), "{cmd:?}\n{text}");
    text
}

pub fn run(cwd: &Path, args: &[&str], expected: i32) -> String {
    checked(Command::new(binary()).current_dir(cwd).args(args), expected)
}

pub fn put(root: &Path, path: &str, body: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, body).unwrap();
}

pub fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn project() -> (TempDir, PathBuf) {
    let temp = tempdir().unwrap();
    run(temp.path(), &["generator", "create", "project"], 0);
    let root = temp.path().join("project");
    (temp, root)
}

pub fn git(root: &Path, args: &[&str]) -> String {
    checked(
        Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args),
        0,
    )
    .trim()
    .to_owned()
}

pub fn state(root: &Path, id: &str) -> serde_json::Value {
    serde_saphyr::from_str(&read(root, &format!(".work/{id}.yaml"))).unwrap()
}

// Exercise the same design record as the browser and JS review fixtures.
pub fn ui_design() -> String {
    checked(
        Command::new("node").current_dir(repo()).args([
            "--input-type=module",
            "-e",
            "import {design} from './tests/ui-fixture.mjs'; process.stdout.write(design)",
        ]),
        0,
    )
}

pub struct WorkspaceSession {
    process: std::process::Child,
    pub address: String,
}
impl WorkspaceSession {
    pub fn start(root: &Path, home: &Path) -> Self {
        use std::io::{BufRead, BufReader};
        let mut session = Self {
            process: Command::new(binary())
                .current_dir(repo())
                .env("HOME", home)
                .arg("workspace")
                .arg(root)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap(),
            address: String::new(),
        };
        session.address = BufReader::new(session.process.stdout.take().unwrap())
            .lines()
            .nth(1)
            .expect("private session URL")
            .unwrap();
        let (host, secret) = session.credentials();
        assert!(host.starts_with("127.0.0.1:"));
        assert_eq!(secret.len(), 64);
        session
    }
    pub fn credentials(&self) -> (&str, &str) {
        self.address
            .strip_prefix("http://")
            .unwrap()
            .split_once("/#")
            .unwrap()
    }
}
impl Drop for WorkspaceSession {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
