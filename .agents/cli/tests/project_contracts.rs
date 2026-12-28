// Project-level contracts. Use actual external tools at their process boundary.
#[path = "harness_flows/common.rs"]
#[allow(dead_code)]
mod common;
use common::*;
use serde_json::{Value as V, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
use tempfile::tempdir;

fn exec(path: &Path, file: &str, data: &str) {
    put(path, file, data);
    fs::set_permissions(path.join(file), fs::Permissions::from_mode(0o755)).unwrap();
}
fn json_file(path: &Path, file: &str) -> V {
    serde_json::from_str(&read(path, file)).unwrap()
}
#[path = "harness_flows/javascript.rs"]
mod javascript;
use javascript::js;
fn copy(root: &Path, file: &str) {
    let dest = root.join(file);
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    checked(
        Command::new("cp")
            .arg("-R")
            .arg(repo().join(file))
            .arg(dest),
        0,
    );
}
#[path = "project_contracts/evals.rs"]
mod evals;
#[path = "project_contracts/knowledge.rs"]
mod knowledge;
#[path = "project_contracts/modular_install.rs"]
mod modular_install;
#[path = "project_contracts/plans.rs"]
mod plans;
#[path = "project_contracts/products.rs"]
mod products;
#[path = "project_contracts/routing.rs"]
mod routing;
#[path = "project_contracts/cli.rs"]
mod rust_cli;
#[path = "project_contracts/stages.rs"]
mod stages;
#[path = "project_contracts/verification.rs"]
mod verification;

#[path = "project_contracts/design.rs"]
mod shadcn_default;
