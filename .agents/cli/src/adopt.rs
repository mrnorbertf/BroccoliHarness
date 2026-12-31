use crate::{components, distribution, plan, registry, roadmap, upgrade};
use anyhow::{Context, Result, anyhow, bail, ensure};
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, BufRead, IsTerminal, Write},
    path::Path,
    process::{Command, Stdio},
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};
use upgrade::{Change, check_idle, local, sha, stat};

const INVENTORY: &str = ".broccoli/install.json";
const ADAPTER: &str = ".broccoli/adoption.json";
const LEGACY: &str = ".work/legacy-acceptance.json";
const LOCK: &str = ".broccoli-upgrade";
const BEGIN: &str = "<!-- broccoli:start -->";
const END: &str = "<!-- broccoli:end -->";
const MANAGERS: &[&str] = &["npm", "pnpm", "yarn", "bun"];
const AGENTS: &[&str] = &["codex", "claude", "cursor", "other"];
const CURSOR: &str = ".cursor/rules/broccoli.mdc";

fn integration(agent: &str) -> &'static str {
    match agent {
        "claude" => "CLAUDE.md",
        "cursor" => CURSOR,
        _ => "AGENTS.md",
    }
}

fn text(root: &Path, path: &str) -> Result<Option<String>> {
    Ok(local(root, path)?.map(String::from_utf8).transpose()?)
}

fn json_text(data: &Value) -> Result<String> {
    Ok(format!("{}\n", serde_json::to_string_pretty(data)?))
}

fn pkg(root: &Path) -> Result<Value> {
    text(root, "package.json")?
        .map_or_else(|| Ok(json!({})), |value| Ok(serde_json::from_str(&value)?))
}

struct Detection {
    manager: String,
    checks: Vec<Vec<String>>,
    stack: Vec<String>,
    agents: Vec<String>,
}

fn detect(root: &Path) -> Result<Detection> {
    let has = |path: &str| -> Result<bool> { Ok(stat(&root.join(path))?.is_some()) };
    let package = pkg(root)?;
    let python = [
        "pyproject.toml",
        "requirements.txt",
        "setup.py",
        "pytest.ini",
    ]
    .into_iter()
    .map(has)
    .collect::<Result<Vec<_>>>()?
    .into_iter()
    .any(|found| found);
    let node = has("package.json")?;
    let rust = has("Cargo.toml")?;
    let manager = if node {
        if let Some(pinned) = package["packageManager"].as_str() {
            pinned.split('@').next().unwrap_or_default()
        } else {
            let mut manager = "npm";
            for (candidate, lock) in [
                ("npm", "package-lock.json"),
                ("pnpm", "pnpm-lock.yaml"),
                ("yarn", "yarn.lock"),
                ("bun", "bun.lock"),
                ("bun", "bun.lockb"),
            ] {
                if has(lock)? {
                    manager = candidate;
                    break;
                }
            }
            manager
        }
    } else if python {
        "python"
    } else if rust {
        "cargo"
    } else {
        "none"
    };
    ensure!(
        MANAGERS.contains(&manager) || matches!(manager, "python" | "cargo" | "none"),
        "Unsupported package manager {manager}"
    );
    let mut checks = Vec::new();
    if MANAGERS.contains(&manager) {
        let scripts = &package["scripts"];
        let names: &[&str] = if scripts["check:ci"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
        {
            &["check:ci"]
        } else {
            &["lint", "typecheck", "test", "build"]
        };
        for name in names {
            if scripts[*name].as_str().is_some_and(|value| {
                !value.trim().is_empty() && !value.contains("no test specified")
            }) {
                checks.push(vec![manager.into(), "run".into(), (*name).into()]);
            }
        }
    } else if manager == "python" {
        let pytest = has("pytest.ini")?
            || ["pyproject.toml", "requirements.txt"]
                .into_iter()
                .map(|path| text(root, path))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .flatten()
                .any(|value| value.contains("pytest"));
        let tests = has("tests")?;
        let files = fs::read_dir(root)?.collect::<std::io::Result<Vec<_>>>()?;
        let top_level = files.iter().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("test") && name.ends_with(".py")
        });
        if pytest {
            checks.push(
                vec!["python3", "-m", "pytest"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            );
        } else if tests || top_level {
            let mut command = vec!["python3", "-m", "unittest", "discover"];
            if tests {
                command.extend(["-s", "tests"]);
            }
            checks.push(command.into_iter().map(str::to_owned).collect());
        }
    } else if manager == "cargo" {
        checks.push(vec!["cargo".into(), "test".into()]);
    }
    let mut stack = Vec::new();
    for (name, present) in [("Node", node), ("Python", python), ("Rust", rust)] {
        if present {
            stack.push(name.into());
        }
    }
    for name in [
        "react",
        "react-native",
        "next",
        "typescript",
        "vite",
        "vue",
        "svelte",
    ] {
        if package["dependencies"].get(name).is_some()
            || package["devDependencies"].get(name).is_some()
        {
            stack.push(name.into());
        }
    }
    for (name, path) in [
        ("GitHub Actions", ".github/workflows"),
        ("OpenSpec", "openspec"),
    ] {
        if has(path)? {
            stack.push(name.into());
        }
    }
    let mut agents = Vec::new();
    for agent in &AGENTS[..3] {
        if has(if *agent == "cursor" {
            ".cursor"
        } else {
            integration(agent)
        })? {
            agents.push((*agent).into());
        }
    }
    if agents.is_empty() {
        agents.push("codex".into());
    }
    Ok(Detection {
        manager: manager.into(),
        checks,
        stack,
        agents,
    })
}

struct Settings {
    profile: String,
    agents: Vec<String>,
    engine: Option<bool>,
    skills: Option<String>,
}

impl Settings {
    fn parse(data: &Value) -> Result<Self> {
        let agents = data["agents"]
            .as_array()
            .context("Select a valid profile and at least one agent")?;
        let agents: Vec<_> = agents
            .iter()
            .map(|agent| agent.as_str().unwrap_or_default().to_owned())
            .collect();
        Self::new(
            data["profile"].as_str().unwrap_or_default().to_owned(),
            agents,
            data["engine"].as_bool(),
            data["skills"].as_str().map(str::to_owned),
        )
    }

    fn new(
        profile: String,
        mut agents: Vec<String>,
        engine: Option<bool>,
        skills: Option<String>,
    ) -> Result<Self> {
        ensure!(
            matches!(profile.as_str(), "recommended" | "minimal" | "custom")
                && !agents.is_empty()
                && agents.iter().all(|agent| AGENTS.contains(&agent.as_str())),
            "Select a valid profile and at least one agent"
        );
        let mut seen = HashSet::new();
        agents.retain(|agent| seen.insert(agent.clone()));
        ensure!(
            engine != Some(false) || skills.as_deref() != Some("none"),
            "Select at least one component"
        );
        Ok(Self {
            profile,
            agents,
            engine,
            skills,
        })
    }

    fn enabled(&self) -> bool {
        self.engine != Some(false)
    }
    fn choice(&self) -> &str {
        self.skills.as_deref().unwrap_or("recommended")
    }
}

pub(crate) fn installed(root: &Path) -> Result<Option<(Value, Vec<u8>)>> {
    let Some(raw) = local(root, INVENTORY)? else {
        return Ok(None);
    };
    let data: Value = serde_json::from_slice(&raw)?;
    ensure!(
        data["format"] == 1
            && data["version"]
                .as_str()
                .and_then(upgrade::version_number)
                .is_some()
            && matches!(
                data["roadmap"].as_str(),
                Some("ROADMAP.md" | ".broccoli/ROADMAP.md")
            )
            && data["files"].is_object()
            && data["blocks"].is_object(),
        "Invalid installation inventory"
    );
    Settings::parse(&data)?;
    Ok(Some((data, raw)))
}

fn replace_first(body: &mut String, before: &str, after: &str) {
    if let Some(offset) = body.find(before) {
        body.replace_range(offset..offset + before.len(), after);
    }
}

fn install_file(path: &str, mut body: String, native: bool, roadmap: &str) -> String {
    if path.ends_with(".toml") || path == ".agents/CONTEXT.md" {
        for (before, after) in [
            ("Rust domain logic", "Domain logic"),
            (
                "Axum, Tower, OpenAPI, and Rust route tests",
                "API contracts and route tests",
            ),
            ("TypeScript, React, performance", "Client code, performance"),
            (
                "Rust operation, Axum adapter, Utoipa owner",
                "operation, adapter, schema owner",
            ),
            ("Axum, OpenAPI, TypeScript", "API, schema, client"),
            (
                "Rust serialization, Axum routes, Utoipa schema, openapi.json, TypeScript validation",
                "serialization, routes, schema, client validation",
            ),
            (
                "React action, TypeScript call, Axum route, Rust operation",
                "user action, client call, route, operation",
            ),
            (
                "Rust, Axum, TypeScript, and React changes",
                "project changes",
            ),
        ] {
            replace_first(&mut body, before, after);
        }
        static API: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"For API follow broccoli-module .*?Tailwind tokens\.").unwrap()
        });
        body = API.replace(&body, "Trace the API from implementation through schema and client validation. Follow the project's components and tokens.").into_owned();
    }
    if !native && !path.ends_with(".rs") {
        body = body
            .replace(".codex/agents", ".agents/roles")
            .replace(r".codex\/agents", r".agents\/roles");
    }
    if path.starts_with(".agents/scripts/") {
        body = body
            .replace("from \"yaml\"", "from \"../runtime/yaml.mjs\"")
            .replace("from \"smol-toml\"", "from \"../runtime/smol-toml.mjs\"");
        if path.ends_with("/roadmap.mjs") {
            replace_first(
                &mut body,
                "const file = \"ROADMAP.md\";",
                &format!("const file = \"{roadmap}\";"),
            );
        } else if path.ends_with("/dashboard.mjs") {
            replace_first(&mut body, "\"ROADMAP.md\"", &format!("\"{roadmap}\""));
        } else if path.ends_with("/workflow.mjs") {
            replace_first(
                &mut body,
                "path !== \"ROADMAP.md\"",
                &format!("path !== \"{roadmap}\""),
            );
        }
    }
    if [".md", ".toml", ".mjs"]
        .iter()
        .any(|extension| path.ends_with(extension))
    {
        for (before, after) in [
            ("pnpm feedback ", "node .agents/scripts/feedback.mjs "),
            ("pnpm preflight", "node .agents/scripts/preflight.mjs"),
            ("pnpm workflow", "node .agents/scripts/workflow.mjs"),
            ("pnpm roadmap", "node .agents/scripts/roadmap.mjs"),
            (
                "pnpm artifacts:validate",
                "node .agents/scripts/artifacts.mjs validate",
            ),
            ("pnpm artifacts ", "node .agents/scripts/artifacts.mjs "),
        ] {
            body = body.replace(before, after);
        }
    }
    if path.ends_with(".md") {
        static LINK: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(\]\((?:\.\./)*)docs/").unwrap());
        body = LINK
            .replace_all(&body.replace("ROADMAP.md", roadmap), "${1}.broccoli/docs/")
            .into_owned();
    }
    body
}

fn runtime_files(
    source: &Path,
    relative: &str,
    files: &mut IndexMap<String, Vec<u8>>,
) -> Result<()> {
    let mut entries = fs::read_dir(source.join(relative))?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        let path = format!(
            "{relative}/{}",
            name.to_str().context("Invalid runtime filename")?
        );
        let kind = entry.file_type()?;
        if kind.is_dir() {
            runtime_files(source, &path, files)?;
        } else if kind.is_file() {
            let bytes = local(source, &path)?.with_context(|| format!("Missing {path}"))?;
            let bytes = if path.ends_with(".mjs") {
                String::from_utf8(bytes)?
                    .replace("/dist/", "/lib/")
                    .into_bytes()
            } else {
                bytes
            };
            files.insert(path.replace("/dist/", "/lib/"), bytes);
        }
    }
    Ok(())
}

fn payload(
    source: &Path,
    config: &Settings,
    roadmap: &str,
    version: &str,
) -> Result<IndexMap<String, Vec<u8>>> {
    let mut files = IndexMap::new();
    files.insert(
        ".agents/VERSION".into(),
        format!("{version}\n").into_bytes(),
    );
    let native = config.agents.iter().any(|agent| agent == "codex");
    let manifest = text(source, "templates/files.txt")?.context("Missing template manifest")?;
    for path in manifest.trim().lines() {
        let docs = path.starts_with("docs/")
            && config.profile != "minimal"
            && path != "docs/project-profile.md";
        if !(path.starts_with(".agents/") || path.starts_with(".codex/agents/") || docs) {
            continue;
        }
        let body = text(source, path)?.with_context(|| format!("Missing {path}"))?;
        let destination = if docs {
            format!(".broccoli/{path}")
        } else if !native {
            path.replacen(".codex/agents/", ".agents/roles/", 1)
        } else {
            path.to_owned()
        };
        ensure!(
            files
                .insert(
                    destination,
                    if path.starts_with(".agents/skills/")
                        && path.split('/').nth(2).is_some_and(|id| source
                            .join(".agents/skills")
                            .join(id)
                            .join("manifest.json")
                            .is_file())
                    {
                        body
                    } else {
                        install_file(path, body, native, roadmap)
                    }
                    .into_bytes()
                )
                .is_none(),
            "Duplicate distribution path: {path}"
        );
    }
    if config.enabled() {
        runtime_files(source, ".agents/runtime", &mut files)?;
    }
    if config.choice() != "recommended" || !config.enabled() {
        let mut utf8 = BTreeMap::new();
        for (path, body) in &files {
            // Only text entries can survive skill selection without the engine.
            if let Ok(body) = std::str::from_utf8(body) {
                utf8.insert(path.clone(), body.to_owned());
            }
        }
        components::select(&mut utf8, config.choice(), config.enabled())?;
        files.retain(|path, bytes| {
            utf8.contains_key(path) || (config.enabled() && std::str::from_utf8(bytes).is_err())
        });
        for (path, body) in utf8 {
            files.insert(path, body.into_bytes());
        }
        if config.enabled() {
            files.move_index(
                files
                    .get_index_of(".agents/skill-sources.yaml")
                    .context("Missing skill registry")?,
                files.len() - 1,
            );
        }
    }
    Ok(files)
}

fn guidance(roadmap: &str, profile: &str) -> String {
    let mut lines = vec![BEGIN.into(), "## Broccoli workflow".into(), String::new(),
        "Keep this project's rules and use the Broccoli workflow for changes. Start from .agents/CONTEXT.md.".into(),
        format!("Use {roadmap} for task tracking. Run node .agents/scripts/roadmap.mjs next."),
        "Preview with node .agents/scripts/plan.mjs \"Goal\". Start with node .agents/scripts/workflow.mjs start ID adaptive \"Goal\".".into(),
        "Before the installation commit, add --worktree off to start in a repository with an existing commit. Use isolated worktrees after committing setup.".into(),
        "Use node .agents/scripts/workflow.mjs for all workflow commands. This project uses .broccoli/adoption.json for checks.".into(),
        "Apply all routed UI skills and review actual narrow and wide renders, keyboard interaction, failure, recovery and outcomes.".into(),
    ];
    if profile != "minimal" {
        lines.push("See .broccoli/docs/ui-review.md and .broccoli/docs/artifacts.md.".into());
    }
    lines.extend(["Respect the existing toolchain and permission boundaries. Do not start paid or remote operations without permission.".into(), END.into()]);
    lines.join("\n")
}

fn queue(
    changes: &mut Vec<Change>,
    path: impl Into<String>,
    old: Option<Vec<u8>>,
    body: Option<Vec<u8>>,
) {
    if old != body {
        changes.push(Change {
            path: path.into(),
            old,
            body,
            mode: None,
        });
    }
}

fn conflict(path: &str) -> anyhow::Error {
    anyhow!("Managed file conflict. No files written: {path}")
}

fn seed(manager: &str, checks: &[Vec<String>]) -> Result<String> {
    json_text(&json!({"version":1,"manager":manager,"checks":checks}))
}

fn parse_checks(body: &str) -> Result<Vec<Vec<String>>> {
    let mut profile = crate::adopted::parse(serde_json::from_str(body)?)?;
    Ok(serde_json::from_value(profile["checks"].take())?)
}

fn validate(root: &Path, adopted: bool) -> Result<()> {
    if adopted {
        crate::preflight::adopted_checks(root)?.context("Missing .broccoli/adoption.json")?;
    }
    for (id, stages) in plan::extension_workflows(root)? {
        println!("{id} {}", stages.join(" → "));
    }
    let roadmap = roadmap::checked_count(root)?;
    println!("ROADMAP.md {roadmap}");
    for route in ["feature", "improvement", "bugfix", "research"] {
        let stages = plan::base_route(&plan::Project(root), route, false)?;
        println!(
            "{route} {}",
            stages
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" → ")
        );
    }
    println!("Stack skills: {}", registry::check_skills(root, false)?);
    println!("Roles and links: {}", registry::check_roles(root, false)?);
    Ok(())
}

#[derive(Default)]
struct Options {
    design_bundle: Option<String>,
    engine: Option<bool>,
    skills: Option<String>,
    profile: Option<String>,
    agents: Option<String>,
    checks: Option<String>,
    dry_run: bool,
    yes: bool,
    repair: bool,
    resume: bool,
    reported_detection: bool,
}

fn save(
    root: &Path,
    changes: &[Change],
    action: &str,
    options: &Options,
    migration: Option<&[u8]>,
    config: Option<&Settings>,
) -> Result<()> {
    ensure!(
        stat(&root.join(LOCK))?.is_none(),
        "Resolve interrupted upgrade in .broccoli-upgrade first"
    );
    if !changes.is_empty() && !options.dry_run {
        upgrade::apply(
            root,
            changes,
            migration.is_some() && options.resume,
            || {
                if let Some(expected) = migration {
                    ensure!(
                        roadmap::legacy_bytes(root)? == expected,
                        "Workflow history changed during upgrade. Retry with workflows idle."
                    );
                }
                Ok(())
            },
            || {
                if config.is_some() {
                    validate(root, true)?;
                }
                Ok(())
            },
        )?;
    }
    println!(
        "{}{action} · {} changes",
        if options.dry_run { "Preview " } else { "" },
        changes.len()
    );
    if options.dry_run {
        for change in changes {
            println!("{}", change.path);
        }
    }
    Ok(())
}

fn managed_path(path: &str) -> bool {
    static PATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\.agents/|\.codex/agents/|\.broccoli/docs/)[A-Za-z0-9_./-]+$").unwrap()
    });
    PATH.is_match(path) && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn block_changes(
    root: &Path,
    changes: &mut Vec<Change>,
    config: &Settings,
    roadmap: &str,
    old: &Value,
    removing: bool,
) -> Result<Map<String, Value>> {
    let mut blocks = Map::new();
    let had_engine = !old.is_null() && old["engine"] != false;
    if !config.enabled() && !had_engine {
        return Ok(blocks);
    }
    let mut visited = HashSet::new();
    for path in config
        .agents
        .iter()
        .map(|agent| integration(agent))
        .chain([".gitignore"])
        .filter(|path| visited.insert(*path))
    {
        let before = local(root, path)?;
        let current = before
            .as_deref()
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| conflict(path))?
            .unwrap_or_default();
        let ignore = path == ".gitignore";
        let (marker, close) = if ignore {
            ("# broccoli:start", "# broccoli:end")
        } else {
            (BEGIN, END)
        };
        let block = if ignore {
            format!("{marker}\n/.work/\n/.broccoli-upgrade/\n/graphify-out/\n{close}")
        } else {
            guidance(roadmap, &config.profile)
        };
        let last = &old["blocks"][path];
        let (mut prefix, suffix) = if !last.is_null() {
            let start = current.find(marker).ok_or_else(|| conflict(path))?;
            let finish = current.find(close).ok_or_else(|| conflict(path))? + close.len();
            ensure!(
                start <= finish
                    && Some(start) == current.rfind(marker)
                    && last["hash"] == sha(&current.as_bytes()[start..finish]),
                "{}",
                conflict(path)
            );
            let start_text = &current[..start];
            let end_text = &current[finish..];
            (
                if last["separator"] == true {
                    start_text.strip_suffix('\n').unwrap_or(start_text)
                } else {
                    start_text
                },
                end_text.strip_prefix('\n').unwrap_or(end_text),
            )
        } else {
            ensure!(
                !had_engine && !current.contains(marker) && !current.contains(close),
                "{}",
                conflict(path)
            );
            (current, "")
        };
        let separator = !prefix.is_empty() && !prefix.ends_with('\n');
        let created = last["created"].as_bool().unwrap_or(before.is_none());
        let preamble = "---\nalwaysApply: true\n---\n";
        if path == CURSOR && created && before.is_none() {
            prefix = preamble;
        }
        if config.enabled() {
            blocks.insert(
                path.into(),
                json!({"hash":sha(block.as_bytes()),"separator":separator,"created":created}),
            );
        }
        let body = if removing || !config.enabled() {
            let remaining = if path == CURSOR && created && prefix == preamble && suffix.is_empty()
            {
                String::new()
            } else {
                format!(
                    "{prefix}{}{suffix}",
                    if separator && !suffix.is_empty() {
                        "\n"
                    } else {
                        ""
                    }
                )
            };
            (!created || !remaining.is_empty()).then(|| remaining.into_bytes())
        } else {
            Some(
                format!(
                    "{prefix}{}{block}\n{suffix}",
                    if separator { "\n" } else { "" }
                )
                .into_bytes(),
            )
        };
        queue(changes, path, before, body);
    }
    Ok(blocks)
}

fn manage(source: &Path, root: &Path, action: &str, options: &Options) -> Result<bool> {
    let package = pkg(source)?;
    let version = package["version"]
        .as_str()
        .context("Missing package version")?;
    let prior = installed(root)?;
    let generated = local(root, upgrade::MANIFEST)?;
    ensure!(
        generated.is_none() || prior.is_none(),
        "Conflicting Broccoli inventories"
    );
    let mut imports = Vec::new();
    if let Some(dir) = &options.design_bundle {
        for (path, text) in crate::design_bundle::sources(dir)? {
            let before = local(root, &path)?;
            ensure!(
                before.as_deref().is_none_or(|old| old == text.as_bytes()),
                "Design source conflict at {path}"
            );
            queue(&mut imports, path, before, Some(text.into_bytes()));
        }
    }
    if let Some(generated) = generated {
        ensure!(
            options.engine != Some(false),
            "Generated applications use workflow scripts. Use create --no-engine for a standalone starter."
        );
        if action == "update" {
            return upgrade::upgrade(
                source,
                version,
                root,
                options.dry_run,
                options.skills.as_deref(),
                options.resume,
            );
        }
        let state = upgrade::previous(source, root, version, Some(generated.clone()))?;
        let mut changes = Vec::new();
        for (path, digest) in state.files {
            let old = local(root, &path)?;
            ensure!(
                old.as_ref().is_some_and(|bytes| sha(bytes) == digest),
                "Managed file conflict: {path}"
            );
            queue(&mut changes, path, old, None);
        }
        if action == "uninstall" {
            check_idle(root, false)?;
            queue(&mut changes, upgrade::MANIFEST, Some(generated), None);
            save(
                root,
                &changes,
                "Remove generated workflow files",
                options,
                None,
                None,
            )?;
            println!(
                "Application sources, scripts, CI and project notes retained. Review references to removed workflow files."
            );
        } else {
            if options.design_bundle.is_some() {
                save(root, &imports, "Import design sources", options, None, None)?;
            }
            println!("Generated project · Broccoli {}", state.installed);
        }
        return Ok(true);
    }
    ensure!(
        prior.is_some() || action == "init",
        "Broccoli is not installed. Run broccoli init"
    );
    let null = Value::Null;
    let old = prior.as_ref().map(|(data, _)| data).unwrap_or(&null);
    let had_engine = !old.is_null() && old["engine"] != false;
    let config = if prior.is_some() {
        let mut config = Settings::parse(old)?;
        if options.engine.is_some() {
            config.engine = options.engine;
        }
        if options.skills.is_some() {
            config.skills = options.skills.clone();
        }
        Settings::new(config.profile, config.agents, config.engine, config.skills)?
    } else if options.engine == Some(false) {
        Settings::new(
            "recommended".into(),
            vec!["codex".into()],
            options.engine,
            options.skills.clone(),
        )?
    } else {
        let detected = detect(root)?;
        let stack = if detected.stack.is_empty() {
            "existing project".into()
        } else {
            detected.stack.join(", ")
        };
        if !options.reported_detection {
            println!("Detected · {stack} · {}", detected.manager);
        }
        let agents = options.agents.as_ref().map_or(detected.agents, |agents| {
            agents
                .split(',')
                .map(|name| name.trim().to_ascii_lowercase())
                .collect()
        });
        let profile = options
            .profile
            .clone()
            .unwrap_or_else(|| "recommended".into());
        ensure!(
            options.checks.is_none() || profile == "custom",
            "Use --profile custom with --checks"
        );
        Settings::new(profile, agents, options.engine, options.skills.clone())?
    };
    let engine = config.enabled();
    let roadmap = match old["roadmap"].as_str() {
        Some(roadmap) => roadmap,
        None if local(root, "ROADMAP.md")?.is_some() => ".broccoli/ROADMAP.md",
        None => "ROADMAP.md",
    };
    let removing = action == "uninstall";
    let mut files = payload(source, &config, roadmap, version)?;
    let mut changes = Vec::new();
    let mut hashes = Map::new();
    if let Some(old_files) = old["files"].as_object() {
        if action == "update" {
            ensure!(
                upgrade::version_number(version)
                    >= old["version"].as_str().and_then(upgrade::version_number),
                "Refusing downgrade"
            );
        }
        for (path, hash) in old_files {
            ensure!(managed_path(path), "Unsafe inventory path");
            let before = local(root, path)?;
            if before.is_none()
                && options.repair
                && files.get(path).is_some_and(|body| *hash == sha(body))
            {
                continue;
            }
            ensure!(
                before.as_ref().is_some_and(|body| *hash == sha(body)),
                "{}",
                conflict(path)
            );
            if removing || !files.contains_key(path) {
                queue(&mut changes, path, before, None);
            }
        }
    }
    if !removing {
        for (path, body) in &files {
            let before = local(root, path)?;
            if let Some(before) = &before
                && old["files"].get(path).is_none()
            {
                ensure!(before == body, "{}", conflict(path));
                continue;
            }
            hashes.insert(path.clone(), json!(sha(body)));
            queue(&mut changes, path, before, Some(body.clone()));
        }
    }
    if prior.is_none() {
        changes.append(&mut imports);
    }
    files.clear();
    let blocks = block_changes(root, &mut changes, &config, roadmap, old, removing)?;

    let mut detection = if engine {
        detect(root)?
    } else {
        Detection {
            manager: "none".into(),
            checks: Vec::new(),
            stack: Vec::new(),
            agents: Vec::new(),
        }
    };
    if let Some(checks) = &options.checks
        && prior.is_none()
    {
        let package = pkg(root)?;
        detection.checks = checks
            .split(',')
            .map(str::trim)
            .map(|script| {
                ensure!(
                    package["scripts"][script]
                        .as_str()
                        .is_some_and(|body| !body.trim().is_empty()),
                    "Unknown check script {script}"
                );
                Ok(vec![detection.manager.clone(), "run".into(), script.into()])
            })
            .collect::<Result<_>>()?;
    }
    let adoption_seed = seed(&detection.manager, &detection.checks)?;
    let mut seeded = Map::new();
    if engine || had_engine {
        for (path, body) in [
            (
                roadmap,
                "# Broccoli roadmap\n\n## Now\n\n## Next\n\n## Later\n\n## Ideas\n\n## Done\n",
            ),
            (ADAPTER, adoption_seed.as_str()),
        ] {
            let before = local(root, path)?;
            ensure!(prior.is_some() || before.is_none(), "{}", conflict(path));
            let old_seed = old["seeded"].get(path);
            if removing || !engine {
                if before
                    .as_ref()
                    .is_some_and(|body| old_seed.is_some_and(|expected| *expected == sha(body)))
                {
                    queue(&mut changes, path, before, None);
                }
            } else {
                ensure!(!had_engine || before.is_some(), "{}", conflict(path));
                if before.is_some() && old_seed.is_none() {
                    continue;
                }
                seeded.insert(
                    path.into(),
                    old_seed
                        .cloned()
                        .unwrap_or_else(|| json!(sha(body.as_bytes()))),
                );
                if before.is_none() {
                    queue(&mut changes, path, before, Some(body.as_bytes().to_owned()));
                }
            }
        }
    }
    if engine && !removing {
        let configured = text(root, ADAPTER)?.unwrap_or(adoption_seed);
        detection.checks = parse_checks(&configured)?;
    }
    let eligible = action == "update"
        && had_engine
        && engine
        && old["version"] == "0.9.0"
        && version == "0.10.0";
    ensure!(
        !options.resume || eligible,
        "--resume-workflows requires a 0.9.0 to 0.10.0 workflow upgrade"
    );
    let migration = if eligible {
        check_idle(root, options.resume)?;
        ensure!(
            local(root, LEGACY)?.is_none(),
            "Legacy history already captured. Resolve {LEGACY} before upgrading."
        );
        let bytes = roadmap::legacy_bytes(root)?;
        changes.insert(
            0,
            Change {
                path: LEGACY.into(),
                old: None,
                body: Some(bytes.clone()),
                mode: Some(0o600),
            },
        );
        Some(bytes)
    } else {
        None
    };

    let replacement = if removing {
        None
    } else {
        let mut config_data =
            json!({"format":1,"version":version,"profile":config.profile,"agents":config.agents});
        if let Some(engine) = config.engine {
            config_data["engine"] = json!(engine);
        }
        if let Some(choice) = &config.skills {
            config_data["skills"] = json!(choice);
        }
        config_data["roadmap"] = json!(roadmap);
        config_data["files"] = Value::Object(hashes);
        config_data["blocks"] = Value::Object(blocks);
        config_data["seeded"] = Value::Object(seeded);
        if old == &config_data {
            prior.as_ref().map(|(_, raw)| raw.clone())
        } else {
            Some(json_text(&config_data)?.into_bytes())
        }
    };
    queue(
        &mut changes,
        INVENTORY,
        prior.as_ref().map(|(_, raw)| raw.clone()),
        replacement,
    );

    if action == "doctor" || (prior.is_some() && action == "init") {
        ensure!(
            changes.is_empty(),
            "Installed version differs. Run broccoli update"
        );
        if options.design_bundle.is_some() {
            save(root, &imports, "Import design sources", options, None, None)?;
        }
        println!(
            "Installation intact · Broccoli {}",
            old["version"].as_str().unwrap_or_default()
        );
    } else {
        save(
            root,
            &changes,
            action,
            options,
            migration.as_deref(),
            (engine && !removing).then_some(&config),
        )?;
    }
    if !removing {
        println!(
            "Workflow · {} · Skills · {}",
            if engine { "enabled" } else { "disabled" },
            config.choice()
        );
        if engine {
            println!("Agents · {} · {}", config.agents.join(", "), config.profile);
            let check_text = detection
                .checks
                .iter()
                .map(|args| args.join(" "))
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "Checks · {}",
                if check_text.is_empty() {
                    "none detected. Configure .broccoli/adoption.json before verification."
                } else {
                    &check_text
                }
            );
            println!("Next · node .agents/scripts/roadmap.mjs next");
        }
    }
    Ok(true)
}

fn version_available(root: &Path, tool: &str) -> bool {
    let mut command = Command::new(tool);
    command
        .current_dir(root)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn dependencies(root: &Path, detection: &Detection) -> Result<Vec<&'static str>> {
    let mut tools = vec!["git", "graphify"];
    match detection.manager.as_str() {
        "python" => tools.push("python3"),
        "cargo" => tools.push("cargo"),
        "none" => {}
        _ => {
            let manager = MANAGERS
                .iter()
                .copied()
                .find(|manager| *manager == detection.manager)
                .context("Unsupported package manager")?;
            tools.push(manager);
        }
    }
    if detection.stack.iter().any(|stack| stack == "Rust") && !tools.contains(&"cargo") {
        tools.push("cargo");
    }
    let missing: Vec<_> = tools
        .into_iter()
        .filter(|tool| !version_available(root, tool))
        .collect();
    for tool in &missing {
        eprintln!(
            "Missing {tool}{}",
            if *tool == "graphify" {
                " · install uv tool install graphifyy==0.8.25 for linked changes"
            } else {
                ""
            }
        );
    }
    if stat(&root.join(".git"))?.is_none() {
        eprintln!("Initialize Git before isolated verification.");
    }
    Ok(missing)
}

fn parse_options(command: &str, args: &[String]) -> Result<Options> {
    let mut options = Options::default();
    let allowed: &[&str] = match command {
        "init" => &[
            "design-bundle",
            "skills",
            "no-engine",
            "yes",
            "agents",
            "profile",
            "checks",
            "dry-run",
        ],
        "update" => &[
            "dry-run",
            "skills",
            "engine",
            "no-engine",
            "resume-workflows",
        ],
        "doctor" => &["fix"],
        "uninstall" => &["yes", "dry-run"],
        _ => bail!("Unknown adoption command {command}"),
    };
    let mut args = args.iter();
    while let Some(argument) = args.next() {
        let (option, inline) = if argument == "-y" {
            ("yes", None)
        } else {
            let body = argument
                .strip_prefix("--")
                .with_context(|| format!("Unexpected argument: {argument}"))?;
            body.split_once('=')
                .map_or((body, None), |(key, value)| (key, Some(value)))
        };
        ensure!(allowed.contains(&option), "Unknown option '--{option}'");
        let mut value = || -> Result<String> {
            inline
                .map(str::to_owned)
                .or_else(|| {
                    args.next()
                        .filter(|value| !value.starts_with('-') || *value == "-")
                        .cloned()
                })
                .with_context(|| format!("Missing value for '--{option}'"))
        };
        match option {
            "skills" => options.skills = Some(value()?),
            "agents" => options.agents = Some(value()?),
            "design-bundle" => options.design_bundle = Some(value()?),
            "profile" => options.profile = Some(value()?),
            "checks" => options.checks = Some(value()?).filter(|value| !value.is_empty()),
            _ => {
                ensure!(
                    inline.is_none(),
                    "Option '--{option}' does not take a value"
                );
                match option {
                    "yes" => options.yes = true,
                    "dry-run" => options.dry_run = true,
                    "fix" => options.repair = true,
                    "resume-workflows" => options.resume = true,
                    "engine" | "no-engine" => {
                        let value = option == "engine";
                        ensure!(
                            options.engine.is_none_or(|engine| engine == value),
                            "Choose either --engine or --no-engine"
                        );
                        options.engine = Some(value);
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    Ok(options)
}

pub(crate) fn initialize_created(
    source: &Path,
    target: &Path,
    engine: bool,
    skills: Option<&str>,
) -> Result<()> {
    let options = Options {
        engine: Some(engine),
        skills: skills.map(str::to_owned),
        profile: Some("recommended".into()),
        yes: true,
        ..Options::default()
    };
    ensure!(
        manage(source, target, "init", &options)?,
        "Resolve existing workflow writers before installing into {}",
        target.display()
    );
    Ok(())
}

fn answer(
    input: &mut impl BufRead,
    output: &mut impl Write,
    prompt: &str,
) -> Result<Option<String>> {
    write!(output, "{prompt}")?;
    output.flush()?;
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

fn choose_settings(
    root: &Path,
    options: &mut Options,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<bool> {
    let detected = detect(root)?;
    let stack = if detected.stack.is_empty() {
        "existing project".into()
    } else {
        detected.stack.join(", ")
    };
    writeln!(output, "Detected · {stack} · {}", detected.manager)?;
    options.reported_detection = true;
    for (value, question, default) in [
        (
            &mut options.skills,
            "Skills (recommended, none or comma-separated IDs) [recommended] ".into(),
            "recommended".into(),
        ),
        (
            &mut options.profile,
            "Profile (recommended, minimal, custom) [recommended] ".into(),
            "recommended".into(),
        ),
        (
            &mut options.agents,
            format!(
                "Agents (codex, claude, cursor, other) [{}] ",
                detected.agents.join(",")
            ),
            detected.agents.join(","),
        ),
    ] {
        if value.as_ref().is_none_or(String::is_empty) {
            let Some(reply) = answer(input, output, &question)? else {
                return Ok(false);
            };
            *value = Some(if reply.is_empty() { default } else { reply });
        }
    }
    let custom = options.profile.as_deref() == Some("custom");
    if custom && options.checks.is_none() && MANAGERS.contains(&detected.manager.as_str()) {
        let Some(reply) = answer(
            input,
            output,
            "Check scripts, comma separated [detected defaults] ",
        )?
        else {
            return Ok(false);
        };
        options.checks = Some(reply).filter(|value| !value.is_empty());
    }
    ensure!(
        options.checks.is_none() || custom,
        "Use --profile custom with --checks"
    );
    Ok(true)
}

fn diagnose(root: &Path, command: &str, repair: bool) -> Result<()> {
    let installation = installed(root)?;
    if installation
        .as_ref()
        .is_some_and(|(config, _)| config["engine"] == false)
    {
        return Ok(());
    }
    let missing = dependencies(root, &detect(root)?)?;
    if repair && missing.contains(&"graphify") {
        let status = Command::new("uv")
            .current_dir(root)
            .args(["tool", "install", "graphifyy==0.8.25"])
            .status()
            .context("Could not start uv")?;
        ensure!(status.success(), "uv exited {status}");
    }
    if command == "doctor" {
        validate(root, installation.is_some())?;
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<bool> {
    let Some((command, tail)) = args.split_first() else {
        return Ok(false);
    };
    if !matches!(command.as_str(), "init" | "update" | "doctor" | "uninstall") {
        return Ok(false);
    }
    (|| -> Result<bool> {
        let mut options = parse_options(command, tail)?;
        ensure!(
            command != "uninstall" || options.dry_run || options.yes,
            "Preview with broccoli uninstall --dry-run, then confirm with broccoli uninstall --yes"
        );
        let root = std::env::current_dir()?.canonicalize()?;
        if command == "init"
            && !options.yes
            && !options.dry_run
            && options.engine != Some(false)
            && io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && !choose_settings(
                &root,
                &mut options,
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
            )?
        {
            println!("Installation cancelled.");
            return Ok(true);
        }
        let source = distribution::source()?;
        let action = if options.repair { "update" } else { command };
        let handled = manage(source.path(), &root, action, &options)?;
        if handled && (command == "doctor" || (command == "init" && !options.dry_run)) {
            diagnose(&root, command, options.repair)?;
        }
        Ok(handled)
    })()
    .map_err(|error| anyhow!("Broccoli · {error:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn removing_a_managed_ignore_block_keeps_later_project_entries() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let before = b"secrets.env".to_vec();
        fs::write(root.join(".gitignore"), &before).unwrap();
        let config = Settings::new("recommended".into(), vec!["codex".into()], None, None).unwrap();
        let mut changes = Vec::new();
        let blocks = block_changes(
            root,
            &mut changes,
            &config,
            "ROADMAP.md",
            &Value::Null,
            false,
        )
        .unwrap();
        for change in changes.drain(..) {
            fs::write(root.join(change.path), change.body.unwrap()).unwrap();
        }
        let mut content = fs::OpenOptions::new()
            .append(true)
            .open(root.join(".gitignore"))
            .unwrap();
        use std::io::Write;
        content.write_all(b"private/\n").unwrap();
        block_changes(
            root,
            &mut changes,
            &config,
            "ROADMAP.md",
            &json!({"blocks":blocks}),
            true,
        )
        .unwrap();
        let ignore = changes
            .iter()
            .find(|change| change.path == ".gitignore")
            .unwrap();
        assert_eq!(
            ignore.body.as_deref(),
            Some(&b"secrets.env\nprivate/\n"[..])
        );
    }

    #[test]
    fn interactive_init_uses_defaults_and_only_asks_for_missing_values() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::write(
            root.join("package.json"),
            r#"{"scripts":{"test":"node --test"}}"#,
        )
        .unwrap();
        fs::write(root.join("CLAUDE.md"), "Project notes").unwrap();
        let mut options = Options {
            profile: Some("custom".into()),
            ..Options::default()
        };
        let mut input = io::Cursor::new(b"\n\n test \n");
        let mut output = Vec::new();
        assert!(choose_settings(root, &mut options, &mut input, &mut output).unwrap());
        assert_eq!(options.profile.as_deref(), Some("custom"));
        assert_eq!(options.skills.as_deref(), Some("recommended"));
        assert_eq!(options.agents.as_deref(), Some("claude"));
        assert_eq!(options.checks.as_deref(), Some("test"));
        let output = String::from_utf8(output).unwrap();
        assert_eq!(output.matches("Detected ·").count(), 1);
        assert!(!output.contains("Profile ("));
        assert!(output.contains("Check scripts, comma separated"));
    }

    #[test]
    fn closing_the_terminal_before_selection_leaves_the_project_unmodified() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("README.md"), "Project notes").unwrap();
        let mut options = Options::default();
        let mut output = Vec::new();
        assert!(
            !choose_settings(
                root,
                &mut options,
                &mut io::Cursor::new(b"".as_slice()),
                &mut output
            )
            .unwrap()
        );
        assert_eq!(fs::read_dir(root).unwrap().count(), 1);
    }

    #[test]
    fn rejects_a_duplicate_check_or_foreign_execution_path() {
        for body in [
            r#"{"version":1,"manager":"npm","checks":[["npm","run","test"],["npm","run","test"]]}"#,
            r#"{"version":1,"manager":"npm","checks":[["/usr/bin/npm","run","test"]]}"#,
        ] {
            assert!(parse_checks(body).is_err());
        }
        assert!(
            parse_checks(r#"{"version":1,"manager":"npm","checks":[["npm","run","test"]]}"#)
                .is_ok()
        );
    }
}
