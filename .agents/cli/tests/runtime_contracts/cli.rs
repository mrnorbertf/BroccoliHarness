use crate::support::{command, native, put, repo};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};
const WORKFLOW: &str = ".agents/scripts/workflow.mjs";
const PROFILE: &str = ".broccoli/adoption.json";
const GUIDANCE: &str = "# Project guidance\n\nUse local code conventions.\n";

fn pack(root: &Path, rust: bool) -> PathBuf {
    let out = root.join("release");
    let prefix = root.join("tool");
    let mut pack = Command::new(if rust { native() } else { "node" });
    pack.current_dir(repo())
        .arg(if rust {
            "pack:cli"
        } else {
            "scripts/pack-cli.mjs"
        })
        .arg("--out")
        .arg(&out);
    command(&mut pack, 0);
    let archives = fs::read_dir(out)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|file| file.extension().is_some_and(|ext| ext == "tgz"))
        .collect::<Vec<_>>();
    assert_eq!(archives.len(), 1, "Expected one installable package");
    fs::create_dir(&prefix).unwrap();
    command(
        Command::new("npm")
            .current_dir(root)
            .args([
                "install",
                "--offline",
                "--ignore-scripts",
                "--no-fund",
                "--no-audit",
                "--prefix",
            ])
            .arg(&prefix)
            .arg(&archives[0])
            .env("npm_config_cache", root.join("npm-cache")),
        0,
    );
    let exe = prefix.join("node_modules/.bin/broccoli");
    assert!(exe.is_file(), "The package exports a broccoli executable");
    exe
}

fn cli(exe: &Path, root: &Path, args: &[&str], expected: i32) -> String {
    command(Command::new(exe).current_dir(root).args(args), expected)
}

fn capture(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, path: &Path, entries: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                visit(root, &path, entries);
            } else {
                let bytes = if kind.is_symlink() {
                    fs::read_link(&path)
                        .unwrap()
                        .as_os_str()
                        .as_encoded_bytes()
                        .to_owned()
                } else {
                    fs::read(&path).unwrap()
                };
                entries.insert(path.strip_prefix(root).unwrap().to_owned(), bytes);
            }
        }
    }
    let mut entries = BTreeMap::new();
    visit(root, root, &mut entries);
    entries
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn dashboard(root: &Path, exe: &Path) {
    let mut server = Server(
        Command::new(exe)
            .current_dir(root)
            .args(["dashboard", "--port", "0"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let stdout = server.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let url = Regex::new(r"http://127\.0\.0\.1:\d+").unwrap();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(found) = url.find(&line) {
                let _ = tx.send(found.as_str().to_owned());
                break;
            }
        }
    });
    let url = rx
        .recv_timeout(Duration::from_secs(15))
        .expect("Dashboard did not start");
    worker.join().unwrap();
    let address: SocketAddr = url.strip_prefix("http://").unwrap().parse().unwrap();
    let timeout = Duration::from_secs(15);
    for path in ["/", "/dashboard.js", "/dashboard.css", "/api/tasks"] {
        let mut socket = TcpStream::connect_timeout(&address, timeout).unwrap();
        socket.set_read_timeout(Some(timeout)).unwrap();
        socket.set_write_timeout(Some(timeout)).unwrap();
        write!(
            socket,
            "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(headers.starts_with("HTTP/1.1 200 "), "{path}: {headers}");
        assert!(!body.is_empty(), "{path}");
        if path == "/" {
            assert!(body.contains("dashboard.js"));
        }
    }
}
fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap()
}
fn profile(root: &Path) -> Value {
    serde_json::from_str(&read(root, PROFILE)).unwrap()
}
fn check(root: &Path, exe: &Path) {
    command(
        Command::new("node")
            .current_dir(root)
            .args([WORKFLOW, "check"]),
        0,
    );
    cli(exe, root, &["doctor"], 0);
}

fn python_adoption(root: &Path, exe: &Path) {
    let python = root.join("python-app");
    for (file, body) in [
        ("AGENTS.md", GUIDANCE),
        (
            ".agents/project-guidance.md",
            "Keep this repository-specific guidance.\n",
        ),
        (".gitignore", "__pycache__/\n"),
        (
            "pyproject.toml",
            "[project]\nname = \"python-app\"\nversion = \"0.1.0\"\n",
        ),
        ("tests/__init__.py", ""),
        (
            "tests/test_app.py",
            "import unittest\n\nclass AppTest(unittest.TestCase):\n    def test_ready(self):\n        self.assertTrue(True)\n",
        ),
    ] {
        put(&python, file, body);
    }
    let guide = python.join("AGENTS.md");
    fs::set_permissions(&guide, fs::Permissions::from_mode(0o600)).unwrap();
    let mode = || fs::metadata(&guide).unwrap().permissions().mode() & 0o777;
    command(
        Command::new("git")
            .current_dir(&python)
            .args(["init", "--quiet"]),
        0,
    );
    command(
        Command::new("git")
            .current_dir(&python)
            .args(["add", "--", "AGENTS.md", "pyproject.toml"]),
        0,
    );
    let before = capture(&python);
    let selection = [
        "--agents",
        "codex,claude,cursor",
        "--profile",
        "recommended",
    ];
    let init = [&["init", "--yes"][..], &selection].concat();
    let dry = [&["init", "--yes", "--dry-run"][..], &selection].concat();
    cli(exe, &python, &dry, 0);
    assert_eq!(capture(&python), before);
    cli(exe, &python, &init, 0);
    let profile = profile(&python);
    assert_eq!(profile["manager"], "python");
    assert!(!profile["checks"].as_array().unwrap().is_empty());
    assert!(python.join(".broccoli/install.json").is_file());
    assert!(read(&python, "AGENTS.md").contains(GUIDANCE.trim()));
    assert_eq!(mode(), 0o600);
    assert!(read(&python, "CLAUDE.md").contains("Broccoli workflow"));
    assert!(
        Regex::new(r"(?s)^---\n.*?alwaysApply: true\n.*?Broccoli workflow")
            .unwrap()
            .is_match(&read(&python, ".cursor/rules/broccoli.mdc"))
    );
    for skill in ["broccoli-accesslint", "broccoli-visualize"] {
        assert!(
            python
                .join(format!(".agents/skills/{skill}/SKILL.md"))
                .exists(),
            "{skill}"
        );
    }
    for file in ["package.json", "Cargo.toml"] {
        assert!(!python.join(file).exists(), "{file}");
    }
    assert_eq!(
        fs::read(python.join(".git/index")).unwrap(),
        before[Path::new(".git/index")]
    );
    check(&python, exe);
    let checkpoint=json!({
        "version":1,"change":"kept","route":"research","mode":"solo","stage":"deliver",
        "status":"done","revision":"saved","history":[{"action":"start"},{"action":"pass","stage":"deliver"}]
    }).to_string();
    put(&python, ".work/kept.yaml", &checkpoint);
    let installed = capture(&python);
    cli(exe, &python, &init, 0);
    cli(exe, &python, &["update", "--dry-run"], 0);
    assert_eq!(capture(&python), installed);
    cli(exe, &python, &["update"], 0);
    assert_eq!(capture(&python), installed);
    put(&python, WORKFLOW, "// Local changes to a managed file\n");
    let edited = capture(&python);
    let conflict = Regex::new("(?i)conflict|modified|changed").unwrap();
    for action in [&["update"][..], &["uninstall", "--yes"][..]] {
        assert!(conflict.is_match(&cli(exe, &python, action, 1)));
        assert_eq!(capture(&python), edited);
    }
    fs::write(python.join(WORKFLOW), &installed[Path::new(WORKFLOW)]).unwrap();
    cli(exe, &python, &["uninstall", "--yes"], 0);
    assert_eq!(read(&python, ".work/kept.yaml"), checkpoint);
    fs::remove_file(python.join(".work/kept.yaml")).unwrap();
    assert_eq!(capture(&python), before);
    assert_eq!(mode(), 0o600);
}

fn node_adoption(root: &Path, exe: &Path) {
    let node = root.join("node-app");
    let package =
        json!({"name":"npm-app","version":"1.0.0","scripts":{"test":"node --test test.mjs"}});
    let lock = json!({"name":"npm-app","version":"1.0.0","lockfileVersion":3,"requires":true,
        "packages":{"":{"name":"npm-app","version":"1.0.0"}}});
    put(
        &node,
        "package.json",
        &format!("{}\n", serde_json::to_string_pretty(&package).unwrap()),
    );
    put(
        &node,
        "package-lock.json",
        &format!("{}\n", serde_json::to_string_pretty(&lock).unwrap()),
    );
    put(
        &node,
        "test.mjs",
        "import assert from \"node:assert/strict\"\nassert.equal(2 + 2, 4)\n",
    );
    let before = capture(&node);
    cli(
        exe,
        &node,
        &["init", "--yes", "--agents", "codex", "--profile", "minimal"],
        0,
    );
    let adopted = profile(&node);
    assert_eq!(adopted["manager"], "npm");
    assert!(
        adopted["checks"]
            .as_array()
            .unwrap()
            .contains(&json!(["npm", "run", "test"]))
    );
    check(&node, exe);
    dashboard(&node, exe);
    cli(exe, &node, &["uninstall", "--yes"], 0);
    assert_eq!(capture(&node), before);
}

fn install_boundaries(root: &Path, exe: &Path) {
    let shared = root.join("shared");
    put(&shared, "owned.txt", "Project owner file\n");
    let linked = root.join("linked-app");
    put(
        &linked,
        "package.json",
        r#"{"name":"linked-app","scripts":{"test":"node --test"}}"#,
    );
    put(&linked, "AGENTS.md", GUIDANCE);
    symlink(&shared, linked.join(".agents")).unwrap();
    let before = capture(&linked);
    let shared_before = capture(&shared);
    let output = cli(exe, &linked, &["init", "--yes"], 1);
    assert!(
        Regex::new("(?i)unsafe|directory|link")
            .unwrap()
            .is_match(&output)
    );
    assert_eq!(capture(&linked), before);
    assert_eq!(capture(&shared), shared_before);
    let bare = root.join("bare-ignore");
    put(&bare, ".gitignore", "secrets.env");
    cli(exe, &bare, &["init", "--yes"], 0);
    fs::OpenOptions::new()
        .append(true)
        .open(bare.join(".gitignore"))
        .unwrap()
        .write_all(b"private/\n")
        .unwrap();
    cli(exe, &bare, &["uninstall", "--yes"], 0);
    assert_eq!(read(&bare, ".gitignore"), "secrets.env\nprivate/\n");
    let invalid = root.join("invalid-config");
    put(&invalid, ".broccoli/config.yaml", "version: [\n");
    put(&invalid, "AGENTS.md", GUIDANCE);
    let before = capture(&invalid);
    cli(exe, &invalid, &["init", "--yes"], 1);
    assert_eq!(capture(&invalid), before);
    assert!(!invalid.join(".broccoli-upgrade").exists());

    let claude = root.join("claude-app");
    let roadmap = "# Library plans\n\n- Review parsing behavior.\n";
    let guidance = "# Project guidance\n\nReview the test fixtures before changing the parser.\n";
    put(&claude, "AGENTS.md", GUIDANCE);
    put(&claude, "CLAUDE.md", guidance);
    put(&claude, "ROADMAP.md", roadmap);
    put(
        &claude,
        "package.json",
        r#"{"name":"claude-app","scripts":{"test":"node --test"}}"#,
    );
    let before = capture(&claude);
    cli(
        exe,
        &claude,
        &[
            "init",
            "--yes",
            "--agents",
            "claude",
            "--profile",
            "minimal",
        ],
        0,
    );
    assert_eq!(read(&claude, "ROADMAP.md"), roadmap);
    assert_eq!(read(&claude, "AGENTS.md"), GUIDANCE);
    let content = read(&claude, "CLAUDE.md");
    assert!(content.contains(guidance.trim()) && content.contains(".broccoli/ROADMAP.md"));
    assert!(read(&claude, ".broccoli/ROADMAP.md").contains("## Now"));
    assert!(!claude.join(".codex/agents").exists());
    check(&claude, exe);
    cli(exe, &claude, &["uninstall", "--yes"], 0);
    assert_eq!(capture(&claude), before);
}

fn starter(root: &Path, exe: &Path) {
    cli(exe, root, &["create", "demo", "--no-install"], 0);
    let app = root.join("demo");
    assert!(read(&app, ".gitignore").contains("node_modules/"));
    for file in [
        "Cargo.lock",
        "pnpm-lock.yaml",
        "DESIGN.md",
        "apps/web/src/main.tsx",
        "apps/backend/src/main.rs",
        ".agents/managed.json",
        WORKFLOW,
    ] {
        assert!(app.join(file).exists(), "{file}");
    }
    let before = capture(&app);
    assert!(
        cli(exe, root, &["create", "demo", "--no-install"], 1)
            .to_lowercase()
            .contains("already exists")
    );
    assert_eq!(capture(&app), before);

    let bin = root.join("fake-bin");
    let log = root.join("setup-call.json");
    put(
        &bin,
        "pnpm",
        r#"#!/usr/bin/env node
const { writeFileSync } = require("node:fs");
writeFileSync(process.env.BROCCOLI_TEST_SETUP_LOG, JSON.stringify({
    args: process.argv.slice(2), cwd: process.cwd(),
}));
process.exitCode = Number(process.env.BROCCOLI_TEST_SETUP_EXIT);
"#,
    );
    fs::set_permissions(bin.join("pnpm"), fs::Permissions::from_mode(0o755)).unwrap();
    let setup = |name: &str, exit: &str, status: i32| {
        command(
            Command::new(exe)
                .current_dir(root)
                .args(["create", name])
                .env(
                    "PATH",
                    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
                )
                .env("BROCCOLI_TEST_SETUP_LOG", &log)
                .env("BROCCOLI_TEST_SETUP_EXIT", exit),
            status,
        )
    };
    assert!(setup("default-demo", "0", 0).contains("Setup complete"));
    let observed: Value = serde_json::from_slice(&fs::read(&log).unwrap()).unwrap();
    assert_eq!(
        observed,
        json!({"args":["run","setup"],"cwd":root.join("default-demo").canonicalize().unwrap()})
    );
    let failure = setup("setup-error", "2", 1);
    assert!(
        Regex::new(r"(?s)Project retained at .*setup-error.*pnpm run setup")
            .unwrap()
            .is_match(&failure),
        "{failure}"
    );
    assert!(root.join("setup-error/pnpm-lock.yaml").exists());
}

fn installed_package(rust: bool) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let exe = pack(root, rust);
    python_adoption(root, &exe);
    node_adoption(root, &exe);
    install_boundaries(root, &exe);
    starter(root, &exe);
}

mod one_command {
    #[test]
    fn manage_an_existing_project() {
        super::installed_package(false);
    }
}

mod rust_cli {
    #[test]
    fn install_and_upgrade_from_the_distributed_cli() {
        super::installed_package(true);
    }
}
