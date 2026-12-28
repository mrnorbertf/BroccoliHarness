use std::{
    collections::HashMap,
    env, fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::LazyLock,
};

use crate::{
    plan::{self, Extensions, Project},
    profile,
    workflow::check,
};
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::{Value, json};

const USAGE: &str = "Expected validate, add TYPE NAME or inspect workflow NAME [--scope TAGS]";

fn project_path(path: &Path) -> Result<PathBuf> {
    let mut root = PathBuf::new();
    for component in std::path::absolute(path)?.components() {
        match component {
            Component::ParentDir if root.parent().is_some() => {
                root.pop();
            }
            Component::ParentDir | Component::CurDir => {}
            component => root.push(component),
        }
    }
    ensure!(
        fs::symlink_metadata(&root).is_ok_and(|meta| meta.is_dir()),
        "Expected a local project directory"
    );
    Ok(root)
}

fn role_guide<'a>(extensions: &'a Extensions, role: &str) -> std::borrow::Cow<'a, str> {
    extensions.roles.get(role).map_or_else(
        || format!(".codex/agents/{role}.toml").into(),
        |path| path.as_str().into(),
    )
}

fn validate(root: &Path) -> Result<(Extensions, Value)> {
    let files = Project(root);
    let extensions = plan::resolve_extensions(&files)?;
    plan::registry_stage_owners(root)?;
    for owner in extensions.owners.values() {
        let path = role_guide(&extensions, owner);
        ensure!(
            files.local(&path, false, false)?.is_some(),
            "Missing role {owner}"
        );
    }
    if let Some(path) = &extensions.profile {
        let path = root.join(path);
        profile::load(path.to_str().context("Invalid profile path")?)?;
    }
    let cwd = env::current_dir()?;
    if cwd == root {
        check::checks()?;
    } else {
        env::set_current_dir(root)?;
        let result = check::checks();
        env::set_current_dir(&cwd)?;
        result?;
    }
    let preferences = plan::local_preferences(&files)?;
    Ok((extensions, preferences))
}

fn parse_flags(args: &[String]) -> Result<HashMap<&str, &str>> {
    const FLAGS: &[&str] = &["extends", "owner", "scope", "stages", "insert", "after"];
    let mut map = HashMap::new();
    let mut iter = args.iter().map(String::as_str).peekable();
    while let Some(arg) = iter.next() {
        if arg == "--" && iter.peek().is_none() {
            break;
        }
        let flag = arg
            .strip_prefix("--")
            .with_context(|| format!("Unexpected argument '{arg}'"))?;
        let (name, value) = flag
            .split_once('=')
            .map_or((flag, None), |(k, v)| (k, Some(v)));
        ensure!(FLAGS.contains(&name), "Unknown option '{arg}'");
        let value = value
            .or_else(|| {
                iter.next()
                    .filter(|value| !value.starts_with('-') || *value == "-")
            })
            .with_context(|| format!("Option '--{name}' argument missing"))?;
        map.insert(name, value);
    }
    Ok(map)
}

fn yaml_scalar(value: &str) -> String {
    static PLAIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9-]*$").expect("static expression"));
    if PLAIN.is_match(value)
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "null" | "true" | "false"
        )
    {
        value.to_owned()
    } else {
        Value::String(value.to_owned()).to_string()
    }
}

fn yaml_list(key: &str, values: &[&str]) -> String {
    if values.is_empty() {
        return format!("{key}: []\n");
    }
    let mut list = format!("{key}:\n");
    for value in values {
        list.push_str(&format!("  - {}\n", yaml_scalar(value)));
    }
    list
}

fn scaffold(
    kind: &str,
    id: &str,
    flags: &HashMap<&str, &str>,
    extensions: &Extensions,
) -> Result<(String, String)> {
    static ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9-]{0,62}$").expect("static expression"));
    static ROLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z]+$").expect("static expression"));
    ensure!(ID.is_match(id), "Invalid extension name");
    const FLAGS_ERROR: &str = "Use add role, stage, skill or workflow with applicable flags";
    let allowed: &[_] = match kind {
        "role" => &[],
        "stage" => &["owner"],
        "skill" => &["scope", "stages"],
        "workflow" => &["extends", "scope", "insert", "after"],
        _ => bail!("{FLAGS_ERROR}"),
    };
    ensure!(
        flags.keys().all(|flag| allowed.contains(flag)),
        "{FLAGS_ERROR}"
    );
    let mut scopes = flags
        .get("scope")
        .map_or_else(Vec::new, |value| value.split(',').collect());
    let entry = match kind {
        "role" => (
            format!("roles/{id}.toml"),
            format!(
                "name = \"{id}\"\ndescription = \"Review {id} evidence\"\nsandbox_mode = \"read-only\"\ndeveloper_instructions = \"Read the assigned contract and report observations, gaps and blockers.\"\n"
            ),
        ),
        "stage" => {
            let owner = flags.get("owner").copied().unwrap_or("reviewer");
            ensure!(ROLE.is_match(owner), "Invalid role");
            let link = if extensions.roles.contains_key(owner) {
                format!("../../roles/{owner}.toml")
            } else {
                format!("../../../.codex/agents/{owner}.toml")
            };
            (
                format!("stages/{id}/CONTEXT.md"),
                format!(
                    "# {id}\n\n[{owner}]({link}) owns this stage.\n\nRead the task and accepted inputs. Report the decision, supporting evidence and unresolved risks. Block if required evidence is missing.\n"
                ),
            )
        }
        "skill" => {
            if scopes.is_empty() {
                scopes.push("web");
            }
            let stages: Vec<_> = flags
                .get("stages")
                .copied()
                .unwrap_or("implement")
                .split(',')
                .collect();
            let scope = yaml_list("scopes", &scopes);
            let stages = yaml_list("stages", &stages);
            (
                format!("skills/{id}/SKILL.md"),
                format!(
                    "---\nname: {}\ndescription: Apply {id} project guidance\n{scope}{stages}---\n\nCheck the project guidance and provide evidence for the relevant criteria.\n",
                    yaml_scalar(id)
                ),
            )
        }
        "workflow" => {
            let base = yaml_scalar(flags.get("extends").copied().unwrap_or("feature"));
            let insert = flags.get("insert").filter(|arg| !arg.is_empty());
            let after = flags.get("after").filter(|arg| !arg.is_empty());
            ensure!(
                insert.is_some() == after.is_some(),
                "Pair --insert with --after"
            );
            let scopes = yaml_list("scopes", &scopes);
            let stages = if let (Some(insert), Some(after)) = (insert, after) {
                format!(
                    "stages:\n  - insert: {}\n    after: {}\n",
                    yaml_scalar(insert),
                    yaml_scalar(after)
                )
            } else {
                "stages: []\n".into()
            };
            (
                format!("workflows/{id}.yaml"),
                format!("id: {}\nextends: {base}\n{scopes}{stages}", yaml_scalar(id)),
            )
        }
        _ => unreachable!("validated extension type"),
    };
    Ok(entry)
}

fn add(
    root: &Path,
    path: &str,
    body: &str,
    validate_file: impl FnOnce() -> Result<()>,
) -> Result<PathBuf> {
    let mut created_dirs = Vec::new();
    let mut written = None;
    let result = (|| {
        let mut parent = root.to_path_buf();
        let mut segments = std::iter::once(".broccoli")
            .chain(path.split('/'))
            .peekable();
        while let Some(segment) = segments.next() {
            parent.push(segment);
            if segments.peek().is_none() {
                break;
            }
            match fs::symlink_metadata(&parent) {
                Ok(meta) => ensure!(meta.is_dir(), "Unsafe extension directory"),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    fs::create_dir(&parent)?;
                    created_dirs.push(parent.clone());
                }
                Err(error) => return Err(error.into()),
            }
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&parent)?;
        written = Some(parent.clone());
        file.write_all(body.as_bytes())?;
        drop(file);
        validate_file()?;
        Ok(parent)
    })();
    if result.is_err() {
        if let Some(file) = written {
            let _ = fs::remove_file(file);
        }
        for dir in created_dirs.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
    }
    result
}

fn inspect(
    root: &Path,
    id: &str,
    scope: Option<&str>,
    extensions: &Extensions,
    preferences: Value,
) -> Result<Value> {
    let variant = extensions.workflows.get(id);
    ensure!(
        variant.is_some() || plan::milestones(id).is_ok(),
        "Unknown workflow"
    );
    let base = variant.map_or(id, |variant| variant.base.as_str());
    let files = Project(root);
    let owners = plan::base_route(&files, base, false)?;
    let stages: Vec<_> = variant.map_or_else(
        || owners.keys().cloned().collect(),
        |variant| variant.stages.clone(),
    );
    let result = plan::inspect_workflow(&files, extensions, base, variant.map(|_| id), scope)?;
    let blockers: Vec<_> = result["blockers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    ensure!(blockers.is_empty(), "{}", blockers.join(". "));
    let mut selected = Vec::new();
    for stage in stages {
        let extended = extensions.owners.get(&stage);
        let role = extended
            .or_else(|| owners.get(&stage))
            .with_context(|| format!("No role for {stage}"))?;
        let contract = if extended.is_some() {
            format!(".broccoli/stages/{stage}/CONTEXT.md")
        } else {
            format!(".agents/stages/{stage}/CONTEXT.md")
        };
        selected.push(json!({
            "stage": stage,
            "owner": role,
            "contract": contract,
            "roleGuide": role_guide(extensions, role),
            "skills": result["stageSkills"].get(&stage).cloned().unwrap_or(json!([])),
        }));
    }
    let source = if variant.is_some() {
        format!(".broccoli/workflows/{id}.yaml")
    } else {
        format!(".agents/workflows/{base}.yaml")
    };
    let mut result = json!({
        "id": id,
        "base": base,
        "source": source,
        "scopes": result["scopes"],
        "stages": selected,
        "knowledge": extensions.knowledge,
    });
    if let Some(profile) = &extensions.profile {
        result["profile"] = json!(profile);
    }
    result["strategies"] = extensions.strategies.clone();
    result["preferences"] = preferences;
    result["digest"] = json!(extensions.digest);
    Ok(result)
}

pub fn run(args: &[String], root: &Path) -> Result<()> {
    let root = project_path(root)?;
    let (extensions, preferences) = validate(&root)?;
    if args == ["validate"] {
        println!("Extensions valid {}", extensions.digest);
        return Ok(());
    }
    let verb = args.first().map_or("", String::as_str);
    let kind = args.get(1).map_or("", String::as_str);
    let id = args.get(2).map_or("", String::as_str);
    let flags = parse_flags(args.get(3..).unwrap_or_default())?;
    if verb == "add" {
        let (path, body) = scaffold(kind, id, &flags, &extensions)?;
        let written = add(&root, &path, &body, || validate(&root).map(|_| ()))?;
        println!("{}", written.display());
        return Ok(());
    }
    ensure!(
        verb == "inspect"
            && kind == "workflow"
            && !id.is_empty()
            && flags.keys().all(|flag| *flag == "scope"),
        "{USAGE}"
    );
    let result = inspect(
        &root,
        id,
        flags.get("scope").copied(),
        &extensions,
        preferences,
    )?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_validation_removes_only_created_scaffold() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path();
        fs::create_dir(root.join(".broccoli"))?;
        let existing = root.join(".broccoli/config.yaml");
        fs::write(&existing, "version: 1\n")?;
        let result = add(root, "stages/new/CONTEXT.md", "a", || bail!("Unknown role"));
        assert!(result.is_err());
        assert!(!root.join(".broccoli/stages").exists());
        assert_eq!(fs::read_to_string(existing)?, "version: 1\n");
        Ok(())
    }

    #[test]
    fn scaffold_rejects_traversal_and_invalid_flag_pairs() {
        let extensions = Extensions::default();
        assert!(scaffold("stage", "../x", &HashMap::new(), &extensions).is_err());
        assert!(
            scaffold(
                "workflow",
                "sample",
                &HashMap::from([("insert", "x")]),
                &extensions
            )
            .is_err()
        );
    }
}
