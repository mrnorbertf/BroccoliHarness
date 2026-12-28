use serde_json::Value;
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

pub fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

// Call production JavaScript modules in their original runtime. Fixtures,
// assertions and test discovery stay in Rust.
pub fn observe(root: &Path, script: &str, input: Value) -> Value {
    let mut child = Command::new("node")
        .args(["--input-type=module", "--eval", script])
        .current_dir(repo())
        .env("BROCCOLI_FIXTURE_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stdout}\n{stderr}");
    serde_json::from_str(stdout.lines().last().unwrap_or(""))
        .unwrap_or_else(|e| panic!("{e}: {stdout}\n{stderr}"))
}

pub fn put(root: &Path, name: &str, contents: &str) {
    let file = root.join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, contents).unwrap();
}

pub fn git(root: &Path, args: &[&str]) -> String {
    command(
        Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args),
        0,
    )
    .trim()
    .to_owned()
}

pub fn command(cmd: &mut Command, code: i32) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(code), "{cmd:?}\n{output}");
    output
}

pub fn native() -> &'static str {
    if std::env::var_os("BROCCOLI_TEST_RELEASE").is_some_and(|v| v == "1") {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/broccoli-cli/release/broccoli"
        )
    } else {
        env!("CARGO_BIN_EXE_broccoli")
    }
}

pub fn stdin(cmd: &mut Command, input: &str, expected: i32) -> (String, String) {
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{cmd:?}\n{stdout}\n{stderr}"
    );
    (stdout, stderr)
}
