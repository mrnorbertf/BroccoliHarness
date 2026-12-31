use super::*;
use std::{collections::BTreeMap, path::PathBuf};

const WORKFLOW: &str = ".agents/scripts/workflow.mjs";
const VISUALIZE: &str = ".agents/skills/broccoli-visualize/SKILL.md";
const TAILWIND: &str = ".agents/skills/broccoli-tailwind-design-system/SKILL.md";
const OWNED: &str = ".agents/skills/team-guidance/SKILL.md";
const ROUTED: &str = ".broccoli/skills/project-review/SKILL.md";
const INSTALL: &str = ".broccoli/install.json";
const LOCAL_SKILL: &str = "\
---
name: project-review
description: Verify the project interaction
scopes: [ui]
stages: [verify]
---
Check the project interaction on both viewports.
";

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(root: &Path, directory: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, all);
            } else {
                all.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut all = BTreeMap::new();
    collect(root, root, &mut all);
    all
}

struct Package {
    directory: tempfile::TempDir,
    binary: PathBuf,
}

impl Package {
    fn install() -> Self {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let release = root.join("release");
        let tool = root.join("tool");
        checked(
            Command::new("node")
                .current_dir(repo())
                .args(["scripts/pack-cli.mjs", "--out"])
                .arg(&release),
            0,
        );
        let tarballs: Vec<_> = fs::read_dir(release)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|value| value == "tgz"))
            .collect();
        assert_eq!(tarballs.len(), 1);
        fs::create_dir(&tool).unwrap();
        checked(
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
                .arg(&tool)
                .arg(&tarballs[0])
                .env("npm_config_cache", root.join("npm-cache")),
            0,
        );
        Self {
            directory,
            binary: tool.join("node_modules/.bin/broccoli"),
        }
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn project(&self, name: &str) -> PathBuf {
        let path = self.root().join(name);
        fs::create_dir(&path).unwrap();
        path
    }

    fn cli(&self, cwd: &Path, args: &[&str], expected: i32) -> String {
        checked(
            Command::new(&self.binary).current_dir(cwd).args(args),
            expected,
        )
    }
}

fn workflow(root: &Path, args: &[&str]) -> String {
    checked(
        Command::new("node")
            .current_dir(root)
            .arg(WORKFLOW)
            .args(args),
        0,
    )
}

fn has(root: &Path, paths: &[&str]) {
    for path in paths {
        assert!(
            root.join(path).exists(),
            "Expected {path} under {}",
            root.display()
        );
    }
}

fn absent(root: &Path, paths: &[&str]) {
    for path in paths {
        assert!(
            !root.join(path).exists(),
            "Unexpected {path} under {}",
            root.display()
        );
    }
}

#[test]
fn select_independent_components() {
    let package = Package::install();
    adopt_existing_stack(&package);
    update_owned_skill_selection_atomically(&package);
    update_legacy_inventory(&package);
    toggle_engine_preserves_local_guidance(&package);
    manage_skills_without_engine(&package);
    create_selected_components(&package);
    disable_default_skills(&package);
    preserve_preexisting_skill(&package);
    reject_invalid_selections(&package);
}

fn adopt_existing_stack(package: &Package) {
    let app = package.project("python-app");
    put(
        &app,
        "pyproject.toml",
        "[project]\nname = \"python-app\"\nversion = \"0.1.0\"\n",
    );
    put(
        &app,
        "test_app.py",
        "import unittest\n\nclass ReadyTest(unittest.TestCase):\n    def test_ready(self):\n        self.assertEqual(2 + 2, 4)\n",
    );
    put(&app, ROUTED, LOCAL_SKILL);
    package.cli(&app, &["init", "--skills", "none", "--yes"], 0);
    has(&app, &[WORKFLOW]);
    absent(
        &app,
        &[".agents/skills", "apps/web", "Cargo.toml", "package.json"],
    );
    let profile = json_file(&app, ".broccoli/adoption.json");
    assert_eq!(profile["manager"], "python");
    let checks = profile["checks"].as_array().unwrap();
    assert!(!checks.is_empty());
    for check in checks {
        let check = check.as_array().unwrap();
        let (exe, args) = check.split_first().unwrap();
        let result = checked(
            Command::new(exe.as_str().unwrap())
                .current_dir(&app)
                .args(args.iter().map(|arg| arg.as_str().unwrap())),
            0,
        );
        assert!(result.contains("Ran 1 test"), "{result}");
    }
    workflow(&app, &["check"]);
    let guidance = workflow(&app, &["skills", "verify", "ui,ai"]);
    assert!(
        guidance.contains(ROUTED) && guidance.contains("--ds JSON"),
        "{guidance}"
    );
    assert!(!guidance.contains(".agents/skills/broccoli-"));
    let before = files(&app);
    package.cli(&app, &["update"], 0);
    assert_eq!(files(&app), before);
}

fn update_owned_skill_selection_atomically(package: &Package) {
    let app = package.project("selective-project");
    let owned = "# Keep team instructions\n";
    put(&app, OWNED, owned);
    package.cli(&app, &["init", "--skills", "none", "--yes"], 0);
    package.cli(&app, &["update", "--skills", "recommended"], 0);
    has(&app, &[VISUALIZE, TAILWIND]);
    let skill = ".agents/skills/broccoli-ui-ux-pro-max";
    let catalog = format!("{skill}/data/products.csv");
    let installed = json_file(&app, &format!("{skill}/manifest.json"));
    for path in installed["files"].as_object().unwrap().keys() {
        let path = format!("{skill}/{path}");
        assert_eq!(
            fs::read(repo().join(&path)).unwrap(),
            fs::read(app.join(&path)).unwrap()
        );
    }
    let data = fs::read(app.join(&catalog)).unwrap();
    fs::remove_file(app.join(&catalog)).unwrap();
    assert!(run(&app, &["skills:check"], 1).contains("data/products.csv"));
    fs::write(app.join(&catalog), data).unwrap();
    run(&app, &["skills:check"], 0);
    let recommended = files(&app);
    package.cli(&app, &["update", "--skills", "visualize", "--dry-run"], 0);
    assert_eq!(files(&app), recommended);
    package.cli(&app, &["update", "--skills", "visualize"], 0);
    has(&app, &[VISUALIZE]);
    absent(&app, &[TAILWIND]);
    workflow(&app, &["check"]);
    assert!(workflow(&app, &["skills", "verify", "visualize"]).contains(VISUALIZE));
    let before = read(&app, VISUALIZE);
    put(&app, VISUALIZE, &format!("{before}\nLocal edits\n"));
    let edited = files(&app);
    let error = package
        .cli(&app, &["update", "--skills", "none"], 1)
        .to_lowercase();
    assert!(
        ["conflict", "modified", "changed"]
            .iter()
            .any(|word| error.contains(word)),
        "{error}"
    );
    assert_eq!(files(&app), edited);
    put(&app, VISUALIZE, &before);
    package.cli(&app, &["update", "--skills", "none"], 0);
    absent(&app, &[VISUALIZE]);
    assert_eq!(read(&app, OWNED), owned);
    workflow(&app, &["check"]);
    assert!(workflow(&app, &["skills", "verify", "ui"]).contains("--ds JSON"));
    package.cli(&app, &["uninstall", "--yes"], 0);
    assert_eq!(
        files(&app),
        [(PathBuf::from(OWNED), owned.as_bytes().to_vec())].into()
    );
}

fn update_legacy_inventory(package: &Package) {
    let app = package.project("legacy-project");
    put(
        &app,
        "package.json",
        "{\"name\":\"legacy\",\"scripts\":{\"test\":\"node --test\"}}\n",
    );
    package.cli(&app, &["init", "--profile", "minimal", "--yes"], 0);
    let mut manifest = json_file(&app, INSTALL);
    let entries = manifest.as_object_mut().unwrap();
    entries.remove("engine");
    entries.remove("skills");
    put(
        &app,
        INSTALL,
        &format!("{}\n", serde_json::to_string_pretty(&manifest).unwrap()),
    );
    let checks = read(&app, ".broccoli/adoption.json");
    let roadmap = read(&app, "ROADMAP.md");
    package.cli(&app, &["update"], 0);
    has(&app, &[VISUALIZE, TAILWIND]);
    assert_eq!(read(&app, ".broccoli/adoption.json"), checks);
    assert_eq!(read(&app, "ROADMAP.md"), roadmap);
}

fn toggle_engine_preserves_local_guidance(package: &Package) {
    let app = package.project("toggle");
    package.cli(&app, &["init", "--skills", "visualize", "--yes"], 0);
    let roadmap = read(&app, "ROADMAP.md").replace("Broccoli roadmap", "Local changes");
    put(&app, "ROADMAP.md", "# Local changes\n");
    package.cli(&app, &["update", "--no-engine"], 0);
    has(&app, &[VISUALIZE]);
    absent(&app, &[WORKFLOW, "AGENTS.md"]);
    assert!(
        package
            .cli(&app, &["update", "--engine"], 1)
            .contains("required sections")
    );
    has(&app, &[VISUALIZE]);
    absent(&app, &[WORKFLOW]);
    assert_eq!(read(&app, "ROADMAP.md"), "# Local changes\n");
    put(&app, "ROADMAP.md", &roadmap);
    package.cli(&app, &["update", "--engine"], 0);
    has(&app, &[WORKFLOW, VISUALIZE]);
    package.cli(&app, &["doctor"], 0);
    assert_eq!(read(&app, "ROADMAP.md"), roadmap);
}

fn manage_skills_without_engine(package: &Package) {
    let app = package.project("skills-project");
    put(&app, "package.json", r#"{"packageManager":"deno@2"}"#);
    put(&app, "AGENTS.md", "# Existing agent instructions\n");
    put(&app, OWNED, "# Keep team instructions\n");
    let before = files(&app);
    package.cli(
        &app,
        &["init", "--no-engine", "--skills", "visualize", "--yes"],
        0,
    );
    let reference = ".agents/skills/broccoli-visualize/references/studio-engines.md";
    has(
        &app,
        &[VISUALIZE, reference, ".agents/licenses/Aaryan1524.md"],
    );
    for file in [VISUALIZE, reference] {
        assert_eq!(read(&app, file), read(repo(), file));
    }
    absent(
        &app,
        &[
            TAILWIND,
            WORKFLOW,
            ".codex",
            "ROADMAP.md",
            ".broccoli/adoption.json",
            "apps",
        ],
    );
    assert_eq!(
        fs::read(app.join("AGENTS.md")).unwrap(),
        before[Path::new("AGENTS.md")]
    );
    package.cli(&app, &["doctor"], 0);
    package.cli(&app, &["uninstall", "--yes"], 0);
    assert_eq!(files(&app), before);
}

fn create_selected_components(package: &Package) {
    let root = package.root();
    package.cli(
        root,
        &[
            "create",
            "reference-app",
            "--no-engine",
            "--skills",
            "none",
            "--no-install",
        ],
        0,
    );
    let reference = root.join("reference-app");
    has(
        &reference,
        &[
            "apps/web/src/main.tsx",
            "apps/backend/src/main.rs",
            "pnpm-lock.yaml",
            "Cargo.lock",
        ],
    );
    absent(
        &reference,
        &[".agents", ".codex", ".broccoli", "ROADMAP.md"],
    );
    let pkg = json_file(&reference, "package.json");
    let scripts = pkg["scripts"].as_object().unwrap();
    for name in ["setup", "api", "dev", "check", "check:ci"] {
        assert!(scripts.contains_key(name), "{name}");
    }
    assert!(
        scripts
            .values()
            .all(|script| !script.as_str().unwrap().contains(".agents/"))
    );
    assert!(!scripts.contains_key("workflow"));

    package.cli(
        root,
        &[
            "create",
            "reference-with-skills",
            "--no-engine",
            "--skills",
            "visualize",
            "--no-install",
        ],
        0,
    );
    let with_skills = root.join("reference-with-skills");
    has(&with_skills, &["apps/web/src/main.tsx", VISUALIZE]);
    absent(&with_skills, &[WORKFLOW, TAILWIND]);

    package.cli(
        root,
        &[
            "create",
            "bare-engine",
            "--template",
            "none",
            "--skills",
            "none",
        ],
        0,
    );
    let bare = root.join("bare-engine");
    has(&bare, &[WORKFLOW]);
    absent(
        &bare,
        &[".agents/skills", "apps", "package.json", "Cargo.toml"],
    );
    workflow(&bare, &["check"]);

    package.cli(
        root,
        &[
            "create",
            "generated-app",
            "--skills",
            "none",
            "--no-install",
        ],
        0,
    );
    let generated = root.join("generated-app");
    let app_source = "apps/web/src/main.tsx";
    let before = fs::read(generated.join(app_source)).unwrap();
    has(&generated, &[WORKFLOW]);
    absent(&generated, &[".agents/skills"]);
    package.cli(&generated, &["update"], 0);
    absent(&generated, &[".agents/skills"]);
    package.cli(&generated, &["update", "--skills", "visualize"], 0);
    has(&generated, &[VISUALIZE]);
    absent(&generated, &[TAILWIND]);
    assert_eq!(fs::read(generated.join(app_source)).unwrap(), before);
}

fn disable_default_skills(package: &Package) {
    let root = package.root();
    package.cli(
        root,
        &["create", "reference-with-engine", "--no-install"],
        0,
    );
    let app = root.join("reference-with-engine");
    has(&app, &[TAILWIND]);
    package.cli(&app, &["update", "--skills", "none"], 0);
    absent(&app, &[".agents/skills"]);
    has(&app, &[WORKFLOW]);
    let links = regex::Regex::new(r"\]\(([^)\s]*skills/[^)\s]+\.md)\)").unwrap();
    for path in ["README.md", "AGENTS.md", ".agents/CONTEXT.md"] {
        for found in links.captures_iter(&read(&app, path)) {
            assert!(
                app.join(Path::new(path).parent().unwrap())
                    .join(&found[1])
                    .exists(),
                "{path} links to {}",
                &found[1]
            );
        }
    }
}

fn preserve_preexisting_skill(package: &Package) {
    let root = package.root();
    package.cli(
        root,
        &[
            "create",
            "preexisting-skill",
            "--skills",
            "none",
            "--no-install",
        ],
        0,
    );
    let app = root.join("preexisting-skill");
    let original = read(repo(), VISUALIZE);
    put(&app, VISUALIZE, &original);
    package.cli(&app, &["update", "--skills", "recommended"], 0);
    has(&app, &[TAILWIND]);
    assert_eq!(read(&app, VISUALIZE), original);
    package.cli(&app, &["update", "--skills", "none"], 0);
    absent(&app, &[TAILWIND]);
    assert_eq!(read(&app, VISUALIZE), original);
}

fn reject_invalid_selections(package: &Package) {
    let app = package.project("invalid-selection");
    put(&app, "AGENTS.md", "# Local rules\n");
    let before = files(&app);
    package.cli(&app, &["init", "--skills", "does-not-exist", "--yes"], 1);
    package.cli(
        &app,
        &["init", "--no-engine", "--skills", "none", "--yes"],
        1,
    );
    assert_eq!(files(&app), before);
    absent(&app, &[INSTALL]);
    package.cli(
        package.root(),
        &[
            "create",
            "empty-selection",
            "--template",
            "none",
            "--no-engine",
            "--skills",
            "none",
        ],
        1,
    );
    package.cli(
        package.root(),
        &[
            "create",
            "unknown-starter",
            "--template",
            "does-not-exist",
            "--no-install",
        ],
        1,
    );
    absent(package.root(), &["empty-selection", "unknown-starter"]);
}
