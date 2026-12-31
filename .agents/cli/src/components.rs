use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use anyhow::{Context, Result, ensure};
use regex::{Captures, Regex};
use serde_json::{Map, Value, json};

const REGISTRY: &str = ".agents/skill-sources.yaml";
const ROLE_SOURCES: &str = ".agents/role-sources.yaml";
const LICENSE_DIR: &str = ".agents/licenses/";

macro_rules! re {
    ($pattern:literal) => {{
        static RE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pattern).expect("static expression"));
        &*RE
    }};
}

fn skill_id(path: &str) -> Option<&str> {
    path.strip_prefix(".agents/skills/")
        .and_then(|path| path.split_once('/').map(|(id, _)| id))
        .filter(|id| !id.is_empty())
}

fn catalog<'a>(paths: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    paths
        .filter(|path| path.ends_with("/SKILL.md"))
        .filter_map(skill_id)
        .collect()
}

fn resolve_skills(available: &BTreeSet<&str>, choice: &str) -> Result<BTreeSet<String>> {
    if choice == "recommended" {
        return Ok(available.iter().map(|id| (*id).to_owned()).collect());
    }
    if choice == "none" {
        return Ok(BTreeSet::new());
    }
    let mut selected = BTreeSet::new();
    for id in choice.split(',') {
        let id = id.trim();
        let id = format!("broccoli-{}", id.strip_prefix("broccoli-").unwrap_or(id));
        ensure!(
            available.contains(id.as_str()),
            "Unknown skill {id}. Run broccoli skills"
        );
        selected.insert(id);
    }
    Ok(selected)
}

pub(crate) fn validate_selection(manifest: &str, choice: &str) -> Result<()> {
    resolve_skills(&catalog(manifest.lines()), choice).map(|_| ())
}

fn normalize_link(path: &str, target: &str) -> String {
    let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
    let mut clean = Vec::new();
    for part in parent.split('/').chain(target.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                if clean.last().is_some_and(|part| *part != "..") {
                    clean.pop();
                } else {
                    clean.push("..");
                }
            }
            part => clean.push(part),
        }
    }
    clean.join("/")
}

pub fn select(files: &mut BTreeMap<String, String>, choice: &str, engine: bool) -> Result<()> {
    if choice == "recommended" && engine {
        return Ok(());
    }
    let selected = resolve_skills(&catalog(files.keys().map(String::as_str)), choice)?;
    let data = crate::plan::parse_yaml(files.get(REGISTRY).context("Missing skill registry")?)?;
    let skills: Map<_, _> = data["skills"]
        .as_object()
        .context("Invalid skill registry")?
        .iter()
        .filter(|(id, _)| selected.contains(id.as_str()))
        .map(|(id, skill)| (id.clone(), skill.clone()))
        .collect();
    let roles = if engine {
        let roles =
            crate::plan::parse_yaml(files.get(ROLE_SOURCES).context("Missing role registry")?)?;
        roles["sources"]
            .as_object()
            .context("Invalid role registry")?
            .clone()
    } else {
        Map::new()
    };
    let notices: BTreeSet<_> = roles
        .values()
        .chain(skills.values())
        .filter_map(|source| source["notice"].as_str())
        .map(|notice| format!("{LICENSE_DIR}{notice}"))
        .collect();
    files.retain(|path, _| {
        if let Some(id) = skill_id(path) {
            selected.contains(id)
        } else if !engine || path.starts_with(LICENSE_DIR) {
            notices.contains(path)
        } else {
            true
        }
    });
    for (path, body) in files.iter_mut() {
        if skill_id(path).is_some() || path.starts_with(LICENSE_DIR) {
            continue;
        }
        if path.ends_with(".toml") {
            *body = re!(r"(?-u:\bbroccoli-(?:module|ai|verify|release)\b)")
                .replace_all(body, |cap: &Captures<'_>| {
                    if selected.contains(&cap[0]) {
                        cap[0].to_owned()
                    } else {
                        "the project guidelines".into()
                    }
                })
                .into_owned();
        } else if path.ends_with(".md") {
            let text = re!(
                r"\[([^\]]+)\]\((?:[./a-zA-Z0-9_-]*/)?skills/(broccoli-[a-zA-Z0-9_-]+)/SKILL\.md\)"
            )
            .replace_all(body, |cap: &Captures<'_>| {
                if selected.contains(&cap[2]) {
                    cap[0].to_owned()
                } else if cap[1] == cap[2] {
                    "the project workflow".into()
                } else {
                    cap[1].to_owned()
                }
            });
            *body = if selected.contains("broccoli-ai") {
                text.into_owned()
            } else {
                text.replacen(" via broccoli-ai", "", 1).replacen(
                    ". Also selects broccoli-ai, once when combined with ai",
                    "",
                    1,
                )
            };
        }
    }
    let installed: BTreeSet<_> = files.keys().cloned().collect();
    for (path, body) in files.iter_mut() {
        if !path.ends_with(".md")
            || skill_id(path).is_none_or(|id| {
                skills
                    .get(id)
                    .is_some_and(|source| source.get("package").is_some())
            })
        {
            continue;
        }
        let text = re!(r"\[([^\]]+)\]\((\.\.?/[^)#]+)(?:#[^)]*)?\)").replace_all(
            body,
            |cap: &Captures<'_>| {
                if installed.contains(&normalize_link(path, &cap[2])) {
                    cap[0].to_owned()
                } else {
                    cap[1].to_owned()
                }
            },
        );
        *body = if engine {
            text.into_owned()
        } else {
            re!(r"(?m)^(# .+)$").replace(&text, "$1\n\nUse this project's own tools. Broccoli stage commands and scope flags apply only with the workflow engine.").into_owned()
        };
    }
    if engine {
        let registry = json!({
            "version": 1,
            "selection": selected.into_iter().collect::<Vec<_>>(),
            "skills": skills
        });
        files.insert(REGISTRY.into(), serde_saphyr::to_string(&registry)?);
    }
    Ok(())
}

fn update(
    files: &mut BTreeMap<String, String>,
    name: &str,
    edit: impl FnOnce(&str) -> String,
) -> Result<()> {
    let value = files
        .get_mut(name)
        .with_context(|| format!("Missing template file {name}"))?;
    *value = edit(value);
    Ok(())
}

pub fn standalone(files: &mut BTreeMap<String, String>) -> Result<()> {
    files.retain(|path, _| {
        !matches!(
            path.as_str(),
            "AGENTS.md" | "CLAUDE.md" | "ROADMAP.md" | "broccoli.yaml"
        ) && ![".agents/", ".broccoli/", ".codex/", "changes/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
            && (!path.starts_with("docs/")
                || matches!(
                    path.as_str(),
                    "docs/project-profile.md" | "docs/design-reference.md"
                ))
    });
    let mut pkg: Value =
        serde_json::from_str(files.get("package.json").context("Missing package.json")?)?;
    let old_scripts = pkg["scripts"]
        .as_object()
        .context("Missing template package scripts")?;
    let mut scripts = Map::new();
    for (name, old) in [("setup", "setup:project"), ("dev", "dev"), ("api", "api")] {
        if let Some(value) = old_scripts.get(old) {
            scripts.insert(name.into(), value.clone());
        }
    }
    scripts.insert(
        "check".into(),
        json!(
            [
                "cargo fmt --all -- --check",
                "cargo clippy --workspace --all-targets --locked -- -D warnings",
                "cargo test --workspace --locked",
                "pnpm --filter web check",
            ]
            .join(" && ")
        ),
    );
    scripts.insert(
        "check:ci".into(),
        json!(
            [
                "pnpm check",
                "pnpm --filter web build",
                "cargo build --locked",
                "pnpm exec playwright test",
            ]
            .join(" && ")
        ),
    );
    pkg["scripts"] = Value::Object(scripts);
    let pkg_fields = pkg
        .as_object_mut()
        .context("Invalid template package.json")?;
    pkg_fields.shift_remove("dependencies");
    let dev: Map<_, _> = ["@playwright/test", "vite"]
        .into_iter()
        .filter_map(|name| {
            pkg_fields["devDependencies"]
                .get(name)
                .map(|value| (name.to_owned(), value.clone()))
        })
        .collect();
    pkg_fields.insert("devDependencies".into(), Value::Object(dev.clone()));
    files.insert(
        "package.json".into(),
        format!("{}\n", serde_json::to_string_pretty(&pkg)?),
    );
    let mut lock = crate::plan::parse_yaml(
        files
            .get("pnpm-lock.yaml")
            .context("Missing pnpm-lock.yaml")?,
    )?;
    let entry = &mut lock["importers"]["."];
    let engine_version = entry["dependencies"]["smol-toml"]["version"]
        .as_str()
        .context("Missing smol-toml in root lockfile")?;
    let engine_only = format!("smol-toml@{engine_version}");
    let entry = entry
        .as_object_mut()
        .context("Missing root lockfile importer")?;
    entry.shift_remove("dependencies");
    entry
        .get_mut("devDependencies")
        .and_then(Value::as_object_mut)
        .context("Missing root lockfile developer dependencies")?
        .retain(|name, _| dev.contains_key(name));
    for field in ["packages", "snapshots"] {
        lock[field]
            .as_object_mut()
            .context("Missing lockfile package map")?
            .shift_remove(&engine_only);
    }
    files.insert("pnpm-lock.yaml".into(), serde_saphyr::to_string(&lock)?);
    update(files, ".github/workflows/check.yml", |text| {
        re!(r"(?m)^      - run: \|\n(?:          [^\n]*\n)+")
            .replace_all(text, |step: &Captures<'_>| {
                if step[0].contains("graphifyy") {
                    String::new()
                } else {
                    step[0].to_owned()
                }
            })
            .into_owned()
    })?;
    update(files, ".gitignore", |text| {
        re!(r"(?m)^(?:graphify-out|\.work|\.broccoli\.local)/\n")
            .replace_all(text, "")
            .into_owned()
    })?;
    update(files, "DESIGN.md", |text| {
        text.replacen(
            "The selection lives in [broccoli.yaml](broccoli.yaml). ",
            "",
            1,
        )
    })?;
    update(files, "docs/project-profile.md", |text| {
        let text = text.replacen(
            "[broccoli.yaml](../broccoli.yaml) stores the target configuration. ",
            "",
            1,
        );
        re!(r"(?m)^\| Search \|[^\n]*\n").replace(&text, "").replacen(" When planning one, follow the [product agent standard](product-agents.md) and [interaction guide](product-agent-experience.md).", "", 1)
    })?;
    let product = pkg["product"].as_str().context("Missing product name")?;
    files.insert("README.md".into(), format!("# {product}\n\n{README}"));
    Ok(())
}

const README: &str = r#"This reference project connects React to Axum through `GET /api/health`.
Select **Check API** to see **API available**. If the service is unavailable,
the button keeps focus so you can retry with Enter.

## Run locally

Use Node 24.18+, pnpm 11.25.0, and Rust 1.98.0 with Cargo, rustfmt and Clippy
on PATH. Run `pnpm setup` from the project root. Then start `pnpm api` and
`pnpm dev` in separate terminals. Open the [web client](http://127.0.0.1:5173)
or [API schema](http://127.0.0.1:3100/api/openapi.json).

## Verify a change

Run `pnpm check` for formatting, Clippy, Rust tests, Biome, TypeScript and Vitest.
Run `pnpm exec playwright install --only-shell chromium` once to install the
headless browser. Add `--with-deps` on a clean Linux system. Stop your local dev
servers and run `pnpm check:ci` to add builds and browser tests. The browser suite
starts its own services on ports 3100 and 5173.

After a Utoipa schema change, run `cargo run --locked -- --openapi > openapi.json`
from the project root and update the client. The Rust test compares the snapshot
with the generated schema.

Use the [project profile](docs/project-profile.md) and [visual guide](DESIGN.md)
to plan your first change.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_only_shipped_skills_and_preserves_active_local_links() -> Result<()> {
        let mut files = BTreeMap::from([
            (REGISTRY.into(), "version: 1\nskills:\n  broccoli-example:\n    notice: example.md\n  broccoli-other:\n    notice: other.md\n".into()),
            (".agents/skills/broccoli-example/SKILL.md".into(), "# Example\n\n[Other](../broccoli-other/SKILL.md) · [License](../../licenses/example.md)".into()),
            (".agents/skills/broccoli-other/SKILL.md".into(), "# Other\n".into()),
            (".agents/licenses/example.md".into(), "example".into()),
            (".agents/licenses/other.md".into(), "other".into()),
        ]);
        assert!(select(&mut files, "../example", false).is_err());
        assert_eq!(files.len(), 5);
        select(&mut files, "example", false)?;
        assert_eq!(files.len(), 2);
        assert!(
            files[".agents/skills/broccoli-example/SKILL.md"]
                .contains("Other · [License](../../licenses/example.md)")
        );
        assert!(
            files[".agents/skills/broccoli-example/SKILL.md"]
                .contains("Use this project's own tools.")
        );
        Ok(())
    }
}
