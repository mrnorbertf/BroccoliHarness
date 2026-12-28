use crate::support::{command, native, observe, put, repo};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn copy(source: &Path, target: &Path) {
    if source.is_dir() {
        fs::create_dir_all(target).unwrap();
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            if !["node_modules", "dist", "target", "test-results", ".work"]
                .contains(&entry.file_name().to_str().unwrap())
            {
                copy(&entry.path(), &target.join(entry.file_name()));
            }
        }
    } else {
        fs::copy(source, target).unwrap();
    }
}

fn files(root: &Path, dir: &Path) -> Vec<PathBuf> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            names.push(entry.path().strip_prefix(root).unwrap().to_owned());
        } else if entry.file_type().unwrap().is_dir() {
            names.extend(files(root, &entry.path()));
        }
    }
    names
}

#[test]
fn generation_copies_only_the_manifest_even_with_local_agent_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for entry in [
        "scripts",
        "package.json",
        ".agents",
        ".codex",
        "docs",
        "templates",
    ] {
        copy(&repo().join(entry), &root.join(entry));
    }
    symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    for file in [
        ".agents/dashboard/dist/local.md",
        ".agents/.work/local.yaml",
        ".codex/agents/local.toml",
        ".agents/scripts/local.mjs",
    ] {
        put(root, file, "local");
    }
    command(
        Command::new("node")
            .current_dir(root)
            .args(["scripts/broccoli.mjs", "create", "pilot"]),
        0,
    );
    let pilot = root.join("pilot");
    let mut output = files(&pilot, &pilot);
    output.sort();
    let manifest = fs::read_to_string(repo().join("templates/files.txt")).unwrap();
    let mut expected: Vec<PathBuf> = manifest
        .trim()
        .lines()
        .chain(["broccoli.yaml", ".agents/VERSION", ".agents/managed.json"])
        .map(PathBuf::from)
        .collect();
    expected.sort();
    assert_eq!(output, expected);
    assert!(!output.iter().any(|file| file.starts_with("openspec")));
    for file in ["proposal.md", "design.md", "ux.md"] {
        assert!(output.contains(&PathBuf::from(format!("changes/project-health/{file}"))));
    }
    let feature = ".agents/workflows/feature.yaml";
    let source = fs::read_to_string(pilot.join(feature)).unwrap();
    put(&pilot, feature, &source.replace("  - implement\n", ""));
    let error = command(
        Command::new(native())
            .current_dir(&pilot)
            .args(["workflow", "check"]),
        1,
    );
    assert!(
        regex::Regex::new(r"feature.*implement")
            .unwrap()
            .is_match(&error),
        "{error}"
    );
}

#[test]
fn reference_workflows_keep_documented_stage_order() {
    let guide = fs::read_to_string(repo().join("docs/harness.md")).unwrap();
    let output = observe(
        repo(),
        r#"
        import { route } from './.agents/scripts/tasks.mjs';
        console.log(JSON.stringify(Object.fromEntries(['feature','improvement','bugfix','research'].map(name => [name, route(name)]))));
    "#,
        Value::Null,
    );
    for (name, expected) in [
        (
            "feature",
            "discovery requirements design implement verify deliver",
        ),
        (
            "improvement",
            "discovery baseline design implement verify deliver",
        ),
        ("bugfix", "diagnose design implement verify deliver"),
        ("research", "discovery collect compare findings"),
    ] {
        let stages: Vec<_> = expected.split_whitespace().collect();
        assert_eq!(output[name], json!(stages));
        assert!(guide.contains(&format!("| {name} | {} |", stages.join(" → "))));
    }
}

#[test]
fn harness_and_product_run_the_same_linked_artifact_check() {
    for (kind, path) in [
        ("harness", "package.json"),
        ("product", "templates/product/package.json"),
    ] {
        let data: Value = serde_json::from_slice(&fs::read(repo().join(path)).unwrap()).unwrap();
        assert!(
            data["devDependencies"]
                .get("@fission-ai/openspec")
                .is_none()
        );
        let scripts = &data["scripts"];
        assert!(scripts.get("spec:validate").is_none());
        assert_eq!(scripts["artifacts"], "sh .agents/cli/run.sh artifacts");
        assert_eq!(
            scripts["artifacts:validate"],
            "sh .agents/cli/run.sh artifacts validate"
        );
        assert_eq!(
            scripts["check"],
            "sh .agents/cli/run.sh preflight --run check:project"
        );
        assert_eq!(
            scripts["check:ci"],
            "sh .agents/cli/run.sh preflight --run check:ci:project"
        );
        assert_eq!(
            scripts["check:project"],
            format!("sh .agents/cli/run.sh check-runner {kind} check")
        );
        assert_eq!(
            scripts["check:ci:project"],
            format!("pnpm check:project && sh .agents/cli/run.sh check-runner {kind} ci")
        );
    }
    assert!(
        fs::read_to_string(repo().join(".agents/scripts/check-inventory.mjs"))
            .unwrap()
            .contains("\"artifacts:validate\"")
    );
}

fn terminal(root: &Path, width: &str, binary: &Path, steps: &[(&str, &str)]) -> String {
    let mut process = Command::new("python3")
        .current_dir(root)
        .arg(repo().join("tests/interactive-terminal.py"))
        .arg(width)
        .arg(binary)
        .env("TERM", "xterm")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(json!(steps).to_string().as_bytes())
        .unwrap();
    let out = process.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    text
}

#[test]
fn choose_installation_components_interactively() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let out = root.join("release");
    let prefix = root.join("tool");
    command(
        Command::new("node")
            .current_dir(repo())
            .args(["scripts/pack-cli.mjs", "--out"])
            .arg(&out),
        0,
    );
    let archives: Vec<_> = fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "tgz"))
        .collect();
    assert_eq!(archives.len(), 1);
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
    let binary = prefix.join("node_modules/.bin/broccoli");
    let package: Value =
        serde_json::from_slice(&fs::read(repo().join("package.json")).unwrap()).unwrap();
    assert_eq!(
        command(Command::new(&binary).current_dir(root).arg("--version"), 0).trim(),
        package["version"]
    );
    assert!(command(Command::new(&binary).current_dir(root), 0).contains("broccoli init"));

    let project = root.join("project");
    let readme = "# My project\n";
    put(&project, "README.md", readme);
    let choose = [
        ("Where would you like to install Broccoli?", "\r"),
        ("Choose components", "\r"),
        ("Choose skills", "\x1b[B\r"),
        ("Select skills", "visualize"),
        ("Filter > visualize", " \r"),
        ("Choose coding agents", "\r"),
    ];
    let mut steps = choose.to_vec();
    steps.push(("Apply these selections?", "\x03"));
    assert!(
        terminal(&project, "52", &binary, &steps)
            .to_lowercase()
            .contains("cancel")
    );
    assert_eq!(files(&project, &project), [PathBuf::from("README.md")]);
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        readme
    );

    *steps.last_mut().unwrap() = ("Apply these selections?", "\r");
    terminal(&project, "96", &binary, &steps);
    let workflow = ".agents/scripts/workflow.mjs";
    let skill = ".agents/skills/broccoli-visualize/SKILL.md";
    assert!(project.join(workflow).exists());
    assert!(project.join(skill).exists());
    let skills: Vec<_> = fs::read_dir(project.join(".agents/skills"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(skills, ["broccoli-visualize"]);
    assert!(!project.join("apps").exists());
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        readme
    );
    assert!(
        command(
            Command::new("node").current_dir(&project).args([
                workflow,
                "skills",
                "verify",
                "visualize"
            ]),
            0
        )
        .contains(skill)
    );

    terminal(
        &project,
        "80",
        &binary,
        &[
            ("Where would you like to install Broccoli?", "\x1b[B\r"),
            ("Name the new project", "\r"),
            ("Enter a name such as garden-app.", "starter-only\r"),
            ("Choose components", "\x1b[B \x1b[B \r"),
            ("Set up the new project?", "\x1b[B\r"),
            ("Apply these selections?", "\r"),
        ],
    );
    let starter = project.join("starter-only");
    assert!(starter.join("apps/web/src/main.tsx").exists());
    assert!(starter.join("apps/backend/src/main.rs").exists());
    assert!(!starter.join(".agents").exists());
    assert!(!starter.join("node_modules").exists());
    terminal(
        &project,
        "96",
        &binary,
        &[
            ("Where would you like to install Broccoli?", "\r"),
            ("Choose components", "\x1b[B \r"),
            ("Apply these selections?", "\r"),
        ],
    );
    assert!(project.join(workflow).exists());
    assert!(!project.join(".agents/skills").exists());
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        readme
    );
}
