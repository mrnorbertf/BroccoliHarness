use crate::support::{command, native, observe, put};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    command(
        Command::new(native())
            .current_dir(root)
            .args(["artifacts", "init", "home", "--ui"]),
        0,
    );
    put(
        root,
        "changes/home/proposal.md",
        "## Goal\nHome\n## Why\nContinuity\n## Approach\nNew route\n### Scenario: Keyboard\nUse Tab.",
    );
    put(
        root,
        "changes/home/design.md",
        "[Proposal](proposal.md)\nUse the router.",
    );
    put(
        root,
        "changes/home/ux.md",
        "[Proposal](proposal.md) [Design](design.md)\nKeep focus visible.",
    );
    dir
}

fn operate(root: &Path, operation: &str, stage: &str, hashes: Value) -> Value {
    observe(
        root,
        r#"
        import {readFileSync} from 'node:fs';
        import {approveDocuments, evidenceGraph, validateChange} from './.agents/scripts/artifacts.mjs';
        const {operation, stage, documents} = JSON.parse(readFileSync(0, 'utf8'));
        const root = process.env.BROCCOLI_FIXTURE_ROOT;
        const state = {change:'home',stage,route:'feature',scope:['ui'],documents};
        process.chdir(root);
        let result, error;
        try {
            if (operation === 'approve') result = approveDocuments(root,state);
            if (operation === 'validate') result = validateChange(root,'home');
            if (operation === 'evidence') result = evidenceGraph(root,state,{scenarios:[{name:'Keyboard',test:'[home] Keyboard',status:'passed'}]},'abc123');
        } catch (e) { error = e.message; }
        console.log(JSON.stringify({result, documents:state.documents, error}));
    "#,
        json!({"operation":operation,"stage":stage,"documents":hashes}),
    )
}

fn graph(root: &Path, out: &Value) -> Value {
    let path = PathBuf::from(
        out["result"]["path"]
            .as_str()
            .unwrap_or_else(|| panic!("{out}")),
    );
    serde_json::from_slice(&fs::read(root.join(path)).unwrap()).unwrap()
}

fn edges(data: &Value) -> &[Value] {
    data["links"]
        .as_array()
        .or_else(|| data["edges"].as_array())
        .unwrap()
}

#[test]
fn connect_the_visual_plan() {
    let dir = fixture();
    let root = dir.path();
    let requirements = operate(root, "approve", "requirements", Value::Null);
    let design = operate(root, "approve", "design", requirements["documents"].clone());
    assert_eq!(design["result"]["version"], "0.8.25");
    let data = graph(root, &design);
    let mut ux: Vec<&str> = edges(&data)
        .iter()
        .filter(|e| e["source"] == "ux")
        .map(|e| e["target"].as_str().unwrap())
        .collect();
    ux.sort_unstable();
    assert_eq!(ux, ["design", "proposal"]);
    let verified = operate(root, "evidence", "design", design["documents"].clone());
    let data = graph(root, &verified);
    let targets: Vec<&Value> = edges(&data)
        .iter()
        .filter(|e| e["source"] == "evidence_0")
        .map(|e| &e["target"])
        .collect();
    assert!(targets.iter().any(|t| **t == "revision"));
    let scenario = data["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["label"] == "Keyboard")
        .unwrap();
    assert!(targets.contains(&&scenario["id"]));
}

#[test]
fn reject_broken_traceability() {
    let dir = fixture();
    let root = dir.path();
    let approved = operate(root, "approve", "requirements", Value::Null);
    put(
        root,
        "changes/home/ux.md",
        "[Proposal](proposal.md)\n<!-- [Design](design.md) -->\nFocus.",
    );
    let error = operate(root, "approve", "design", approved["documents"].clone());
    assert!(error["error"].as_str().unwrap().contains("design.md"));
    put(
        root,
        "changes/home/ux.md",
        "[Proposal](proposal.md) [Design](design.md)\nFocus.",
    );
    let approved = operate(root, "approve", "design", approved["documents"].clone());
    put(
        root,
        "changes/home/design.md",
        "[Proposal](proposal.md)\nA different route.",
    );
    let error = operate(root, "approve", "implement", approved["documents"].clone());
    assert!(
        error["error"]
            .as_str()
            .unwrap_or("")
            .contains("Changed design"),
        "{error}"
    );
    put(
        root,
        "changes/home/design.md",
        "[Proposal](proposal.md) [Ghost](missing.md)\nInvalid.",
    );
    let error = operate(root, "validate", "implement", Value::Null);
    assert!(error["error"].as_str().unwrap().contains("Broken link"));
    put(
        root,
        "changes/home/design.md",
        "[Proposal](proposal.md)\nValid.",
    );
    fs::remove_file(root.join("changes/home/ux.md")).unwrap();
    let error = operate(root, "approve", "implement", approved["documents"].clone());
    assert!(
        regex::Regex::new("Missing .*ux.md")
            .unwrap()
            .is_match(error["error"].as_str().unwrap())
    );
    symlink("design.md", root.join("changes/home/ux.md")).unwrap();
    let error = operate(root, "validate", "implement", Value::Null);
    assert!(error["error"].as_str().unwrap().contains("Unsafe"));
}
