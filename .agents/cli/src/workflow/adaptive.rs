use std::{path::Path, process::Command};

use anyhow::{Context, Result, ensure};
use indexmap::IndexSet;
use serde_json::{Map, Value, json};

use crate::{plan, revision};

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(dir).args(args).output()?;
    ensure!(output.status.success(), "Git {} failed", args[0]);
    Ok(String::from_utf8(output.stdout)?)
}

fn commit_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|ch| ch.is_ascii_digit() || (b'a'..=b'f').contains(&ch))
}

struct Comparison {
    fingerprints: Map<String, Value>,
    merged: bool,
}

fn comparison(dir: &Path, base: &str) -> Option<Comparison> {
    if !commit_id(base) {
        return None;
    }
    let top = git(dir, &["rev-parse", "--show-toplevel"]).ok()?;
    if Path::new(top.trim_end()).canonicalize().ok()? != dir.canonicalize().ok()? {
        return None;
    }
    git(dir, &["merge-base", "--is-ancestor", base, "HEAD"]).ok()?;
    let (data, _) = revision::baseline(dir, base).ok()?;
    let fingerprints = match data {
        Value::Object(map) => map,
        _ => return None,
    };
    if fingerprints.keys().any(|path| path.contains('\u{fffd}')) {
        return None;
    }
    let range = format!("{base}..HEAD");
    let merges = git(dir, &["rev-list", "--merges", "-1", &range]).ok()?;
    Some(Comparison {
        fingerprints,
        merged: !merges.is_empty(),
    })
}

fn owned_comparison(dir: &Path, base: &str, state: &Value) -> Option<Comparison> {
    let combined = comparison(dir, base)?;
    let distinct_upstream = || -> Option<Comparison> {
        let branch = state["worktree"]["base"]
            .as_str()
            .filter(|branch| branch.starts_with("refs/heads/"))?;
        git(dir, &["check-ref-format", branch]).ok()?;
        let tip = git(dir, &["show-ref", "--verify", "--hash", branch]).ok()?;
        let tip = tip.trim();
        if !commit_id(tip) {
            return None;
        }
        let upstream = git(dir, &["merge-base", "--all", tip, "HEAD"]).ok()?;
        let upstream = upstream.trim();
        if upstream == base || !commit_id(upstream) {
            return None;
        }
        git(dir, &["merge-base", "--is-ancestor", base, upstream]).ok()?;
        comparison(dir, upstream).filter(|owned| !owned.merged)
    };
    distinct_upstream().or(Some(combined))
}

fn changed_paths(dir: &Path, state: &Value) -> Vec<String> {
    let Some(base) = state["verificationBase"].as_str() else {
        return Vec::new();
    };
    let Some(comparison) = owned_comparison(dir, base, state) else {
        return Vec::new();
    };
    let Some(inherited) = state["inheritedPaths"]
        .as_object()
        .filter(|_| !comparison.merged)
    else {
        return comparison
            .fingerprints
            .into_iter()
            .map(|(key, _)| key)
            .collect();
    };
    let mut changed: Vec<_> = comparison
        .fingerprints
        .iter()
        .filter(|(path, current)| inherited.get(*path) != Some(*current))
        .map(|(path, _)| path.clone())
        .collect();
    changed.extend(
        inherited
            .keys()
            .filter(|path| !comparison.fingerprints.contains_key(*path))
            .cloned(),
    );
    changed.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    changed
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn union<'a>(first: &'a Value, second: &'a Value) -> Vec<&'a str> {
    list(first)
        .iter()
        .chain(list(second))
        .filter_map(Value::as_str)
        .filter(|item| !item.is_empty())
        .collect::<IndexSet<_>>()
        .into_iter()
        .collect()
}

struct Adaptation {
    result: Value,
    risk: String,
    gates: Vec<String>,
    roles: Vec<String>,
    scopes: Vec<String>,
    grew: bool,
}

fn assess(state: &Value, dir: &Path, inputs: &Value) -> Result<Adaptation> {
    let previous = &state["adaptive"];
    let result = plan::preview_adaptive(dir, state, inputs, &changed_paths(dir, state))?;
    let blockers = list(&result["blockers"]);
    ensure!(
        blockers.is_empty(),
        "{}",
        blockers
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(". ")
    );
    let order = ["low", "medium", "high"];
    let index = |risk: &Value| order.iter().position(|name| risk == *name);
    let risk = index(&previous["risk"])
        .max(index(&result["risk"]))
        .map(|index| order[index].to_owned())
        .context("Invalid adaptive risk")?;
    let gates: Vec<String> = union(&previous["gates"], &result["gates"])
        .into_iter()
        .map(str::to_owned)
        .collect();
    let roles: Vec<String> = union(&state["roles"], &result["roles"])
        .into_iter()
        .map(str::to_owned)
        .collect();
    let scopes: Vec<String> = union(&state["scope"], &result["scopes"])
        .into_iter()
        .map(str::to_owned)
        .collect();
    let grew = result["workflow"] != state["workflow"]
        || previous["risk"] != risk
        || gates.len() > list(&previous["gates"]).len()
        || roles.len() > list(&state["roles"]).len()
        || scopes.len() > list(&state["scope"]).len();
    Ok(Adaptation {
        result,
        risk,
        gates,
        roles,
        scopes,
        grew,
    })
}

pub(super) fn check(state: &Value, root: &Path) -> Result<()> {
    if state["adaptive"].is_null() {
        return Ok(());
    }
    let assessment = assess(state, root, &state["adaptive"]["inputs"])?;
    let id = state["change"].as_str().context("Missing change name")?;
    ensure!(
        !assessment.grew,
        "Risk or scope grew. Run workflow replan {id} with a reason"
    );
    Ok(())
}

pub(super) fn replan(state: &mut Value, root: &Path, model: Option<&str>) -> Result<bool> {
    let prior = state["adaptive"].clone();
    ensure!(!prior.is_null(), "Only adaptive starts support replan");
    let mut inputs = prior["inputs"].clone();
    ensure!(inputs.is_object(), "Invalid adaptive inputs");
    if let Some(model) = model {
        inputs["planningModel"] = json!(model);
    }
    let assessment = assess(state, root, &inputs)?;
    let result = assessment.result;
    state["route"] = result["route"].clone();
    if let Some(workflow) = result.get("workflow") {
        state["workflow"] = workflow.clone();
        state["extensionDigest"] = result["extensionDigest"].clone();
    }
    state["mode"] = result["mode"].clone();
    if !assessment.roles.is_empty() {
        state["roles"] = json!(assessment.roles);
    }
    if !assessment.scopes.is_empty() {
        state["scope"] = json!(assessment.scopes);
    }
    state
        .as_object_mut()
        .context("Invalid checkpoint")?
        .shift_remove("size");
    if state["mode"] == "auto"
        || (state["mode"] == "solo" && assessment.risk == "low" && result["size"] == "small")
    {
        state["size"] = result["size"].clone();
    }
    let mut adaptive = json!({
        "inputs": inputs,
        "risk": assessment.risk,
        "gates": assessment.gates,
        "agents": result["agents"],
        "skills": result["skills"],
        "effective": {"route":result["route"], "mode":result["mode"], "size":result["size"]},
    });
    if let Some(recommendation) = prior.get("recommendation") {
        adaptive["recommendation"] = recommendation.clone();
        if let Some(deviations) = prior.get("deviations") {
            adaptive["deviations"] = deviations.clone();
        }
    }
    state["adaptive"] = adaptive;
    Ok(assessment.grew)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn detects_growth_before_mutating_and_preserves_the_original_recommendation() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let recommendation = json!({"route":"feature","mode":"solo","size":"small"});
        let mut state = json!({
            "change":"plan-demo","goal":"Improve shared rules","route":"feature","mode":"solo",
            "size":"small","history":[],
            "adaptive":{
                "inputs":{"files":["apps/backend/src/auth.rs"],"mode":"solo"},
                "gates":["behavior"],"risk":"low","recommendation":recommendation,"deviations":[]
            }
        });
        let original = state.clone();
        let error = check(&state, &root).expect_err("scope grew");
        assert!(error.to_string().starts_with("Risk or scope grew."));
        assert_eq!(state, original);
        assert!(replan(&mut state, &root, Some("gpt-6.3-astra"))?);
        assert_eq!(state["mode"], "solo");
        assert!(state.get("size").is_none());
        assert_eq!(state["adaptive"]["risk"], "high");
        assert_eq!(state["adaptive"]["recommendation"], recommendation);
        assert_eq!(
            state["adaptive"]["inputs"]["planningModel"],
            "gpt-6.3-astra"
        );
        check(&state, &root)?;
        Ok(())
    }

    #[test]
    fn leaves_inherited_edits_out_until_their_contents_change() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let dir = fixture.path();
        git(dir, &["init", "-q"])?;
        fs::write(dir.join("README.md"), "base")?;
        git(dir, &["add", "README.md"])?;
        git(
            dir,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "commit",
                "-m",
                "Base",
            ],
        )?;
        let base = git(dir, &["rev-parse", "HEAD"])?;
        let base = base.trim();
        fs::write(dir.join("README.md"), "inherited")?;
        fs::write(dir.join("schema,local.rs"), "inherited source")?;
        let (inherited, _) = revision::baseline(dir, base)?;
        let state = json!({"verificationBase":base,"inheritedPaths":inherited});
        assert!(changed_paths(dir, &state).is_empty());
        fs::write(dir.join("README.md"), "base")?;
        fs::write(dir.join("schema,local.rs"), "edited source")?;
        assert_eq!(changed_paths(dir, &state), ["README.md", "schema,local.rs"]);
        Ok(())
    }
}
