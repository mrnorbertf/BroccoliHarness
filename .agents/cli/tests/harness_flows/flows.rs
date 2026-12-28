#[path = "flows/evals.rs"]
mod evals;
#[path = "flows/roles.rs"]
mod roles;
#[path = "flows/wizard.rs"]
mod wizard;
#[path = "flows/worktree.rs"]
mod worktree;

use crate::common::{self, checked, git};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn initial_commit(root: &Path) {
    git(root, &["init", "-b", "main"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Fixture"]);
}

fn title_command(root: &Path, fixture: &str) {
    let mut pkg: serde_json::Value =
        serde_json::from_str(&common::read(root, "package.json")).unwrap();
    let scripts = pkg["scripts"].as_object_mut().unwrap();
    scripts.remove("dev");
    scripts.remove("api");
    scripts.insert("check:ci".into(), "node title-ci.mjs".into());
    common::put(root, "package.json", &pkg.to_string());
    common::put(
        root,
        "title-ci.mjs",
        include_str!("../../../../tests/fixtures/title-ci.mjs"),
    );
    common::put(root, "tests/title.test.mjs", fixture);
}

struct Workflow {
    _dir: TempDir,
    root: PathBuf,
}

impl Workflow {
    fn new() -> Self {
        let (dir, root) = common::project();
        Self { _dir: dir, root }
    }

    fn workflow(&self, expected: i32, args: &[&str]) -> String {
        let args: Vec<_> = std::iter::once("workflow")
            .chain(args.iter().copied())
            .collect();
        common::run(&self.root, &args, expected)
    }

    fn run(&self, args: &[&str]) -> String {
        self.workflow(0, args)
    }

    fn fail(&self, args: &[&str]) -> String {
        self.workflow(1, args)
    }

    fn read(&self, path: &str) -> String {
        common::read(&self.root, path)
    }

    fn put(&self, path: &str, body: &str) {
        common::put(&self.root, path, body)
    }
}
