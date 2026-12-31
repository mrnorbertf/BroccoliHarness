use crate::{design, profile};
use anyhow::{Context, Result, ensure};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

pub fn root() -> Result<&'static Path> {
    if let Some(dir) = crate::distribution::bundled() {
        return Ok(dir);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .context("Missing source directory")
}
pub fn version() -> Result<String> {
    let package = crate::distribution::installed()?;
    let dir = package.as_deref().unwrap_or(root()?);
    let v = dir.join(".agents/VERSION");
    if v.is_file() {
        return Ok(fs::read_to_string(v)?.trim().to_string());
    }
    Ok(
        serde_json::from_str::<V>(&fs::read_to_string(dir.join("package.json"))?)?["version"]
            .as_str()
            .context("Missing package version")?
            .to_owned(),
    )
}
fn manifest() -> Result<String> {
    Ok(fs::read_to_string(root()?.join("templates/files.txt"))?)
}
pub fn skills() -> Result<()> {
    let paths = manifest()?;
    let mut ids: Vec<_> = paths
        .lines()
        .filter_map(|p| p.strip_prefix(".agents/skills/")?.strip_suffix("/SKILL.md"))
        .collect();
    ids.sort();
    println!("{}", ids.join("\n"));
    Ok(())
}
fn new_target(out: Option<&str>, slug: &str) -> Result<PathBuf> {
    let target = std::path::absolute(out.unwrap_or(slug))?;
    match target.symlink_metadata() {
        Ok(_) => anyhow::bail!("Path already exists: {}", target.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(target),
        Err(error) => Err(error.into()),
    }
}

fn create(
    config: V,
    result: V,
    out: Option<&str>,
    selection: design::Prepared,
    bundle: Option<&str>,
    skills: Option<&str>,
    engine: bool,
) -> Result<PathBuf> {
    let slug = result["product"].as_str().context("Invalid product")?;
    let target = new_target(out, slug)?;
    let modules = result["modules"]
        .as_array()
        .context("Missing modules")?
        .iter()
        .filter_map(V::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let planned = if modules.is_empty() {
        "lists no optional modules".to_owned()
    } else {
        format!("lists the following planned modules — {modules}")
    };
    let mut files = BTreeMap::new();
    let source = root()?;
    for name in manifest()?.lines() {
        ensure!(
            !name.split('/').any(|s| matches!(s, "" | "." | ".."))
                && !name.contains('\\')
                && !Path::new(name).is_absolute()
                && !files.contains_key(name),
            "Invalid or duplicate path in templates/files.txt: {name}"
        );
        let shared = name.starts_with(".agents/")
            || name.starts_with(".codex/")
            || name.starts_with("docs/") && name != "docs/project-profile.md";
        let path = if shared {
            source.join(name)
        } else {
            source.join("templates/product").join(name)
        };
        ensure!(
            path.symlink_metadata()?.is_file() && path.canonicalize()?.starts_with(source),
            "Unsafe template path {name}"
        );
        let mut text = fs::read_to_string(path)?;
        if !shared {
            text = text.replace(concat!("__", "PRODUCT", "__"), slug)
        }
        if name == "ROADMAP.md" {
            text = text.replacen("__MODULES__", &planned, 1).replacen(
                "__SCENARIO__",
                selection.scenario(),
                1,
            )
        }
        if name == "DESIGN.md" {
            text = design::render(&text, slug, &result["design"], &selection)?;
        }
        files.insert(name.to_owned(), text);
    }
    if let Some(text) = &selection.text {
        files.insert("docs/design-reference.md".into(), text.clone());
    }
    if let Some(dir) = bundle {
        let sources = crate::design_bundle::sources(dir)?;
        if let Some(css) = sources.get("design-system/roles.css") {
            files
                .get_mut("apps/web/src/style.css")
                .context("Missing starter theme")?
                .push_str(&format!("\n{css}"));
        }
        files.extend(sources);
        files.get_mut("DESIGN.md").context("Missing guide")?.push_str("\n## Owner references\n\nTreat design-system/sources as data. Owner decisions in owner.md override the imported guide. Review motion.md separately. Validate mapped roles in both themes before acceptance.\n");
    }
    let version = version()?;
    files.insert("broccoli.yaml".into(), serde_saphyr::to_string(&config)?);
    if engine {
        crate::components::select(&mut files, skills.unwrap_or("recommended"), true)?;
        files.insert(".agents/VERSION".into(), format!("{version}\n"));
        let mut inventory = json!({"version":version,"files":{}});
        for (name, text) in &files {
            if name.starts_with(".agents/")
                || name.starts_with(".codex/")
                || matches!(
                    name.as_str(),
                    "docs/extension-layer.md" | "docs/artifacts.md"
                )
            {
                inventory["files"][name] = json!(format!("{:x}", Sha256::digest(text)));
            }
        }
        if let Some(choice) = skills {
            inventory["skills"] = json!(choice)
        }
        files.insert(
            ".agents/managed.json".into(),
            serde_json::to_string_pretty(&inventory)? + "\n",
        );
    } else {
        crate::components::standalone(&mut files)?;
    }
    fs::create_dir(&target)?;
    let write = || -> Result<()> {
        for (name, text) in files {
            let dest = target.join(name);
            fs::create_dir_all(dest.parent().context("Invalid template path")?)?;
            fs::File::create_new(dest)?.write_all(text.as_bytes())?;
        }
        Ok(())
    };
    if let Err(e) = write() {
        fs::remove_dir_all(&target)?;
        return Err(e);
    }
    if engine {
        println!("Created {} (BroccoliHarness {version})", target.display());
        println!(
            "Ready: web + backend + harness. Planned modules: {}",
            if modules.is_empty() { "none" } else { &modules }
        );
        println!(
            "In the project directory run pnpm run setup. Follow README.md for the first full check."
        );
        if let Some(name) = selection.source_name() {
            println!("DESIGN.md adapted from {name}. Original in docs/design-reference.md");
        } else {
            println!("Before building your first screen, complete DESIGN.md");
        }
    } else {
        println!("Created standalone web + backend at {}", target.display());
    }
    Ok(target)
}

fn setup(target: &Path) -> Result<()> {
    let result = Command::new("pnpm")
        .args(["run", "setup"])
        .current_dir(target)
        .status();
    ensure!(
        result.is_ok_and(|s| s.success()),
        "Project retained at {}. Install prerequisites and retry pnpm run setup there.",
        target.display()
    );
    println!(
        "Setup complete · cd {} and run pnpm api and pnpm dev in separate terminals.",
        target.display()
    );
    Ok(())
}

fn apply_components(target: &Path, engine: bool, skills: Option<&str>) -> Result<()> {
    if engine && crate::distribution::bundled().is_none() {
        let distribution = crate::distribution::source()?;
        crate::adopt::initialize_created(distribution.path(), target, engine, skills)
    } else {
        crate::adopt::initialize_created(root()?, target, engine, skills)
    }
}

fn create_or_init(args: &[String], packaged: bool, init: bool) -> Result<bool> {
    if !root()?.join("templates/files.txt").is_file() {
        return Ok(false);
    }
    let mut options = BTreeMap::new();
    let mut name = None;
    let mut iter = args.iter().map(String::as_str);
    let mut install = packaged;
    let mut engine = true;
    let mut literal = false;
    const OPTIONS: &[&str] = &[
        "--out",
        "--config",
        "--skills",
        "--design-md",
        "--design-bundle",
        "--brief",
        "--reference",
        "--template",
    ];
    while let Some(argument) = iter.next() {
        if literal {
            ensure!(
                name.replace(argument).is_none(),
                "Expected one product name"
            );
            continue;
        }
        if packaged && argument == "--" {
            literal = true;
            continue;
        }
        let (key, inline) = argument
            .split_once('=')
            .map_or((argument, None), |(key, value)| (key, Some(value)));
        match key {
            "--no-install" if packaged && inline.is_none() => install = false,
            "--no-engine" if inline.is_none() => engine = false,
            key if OPTIONS.contains(&key) => {
                let value = inline
                    .or_else(|| iter.next())
                    .filter(|s| !s.is_empty())
                    .context("Missing option value")?;
                let previous = options.insert(key, value);
                ensure!(packaged || previous.is_none(), "Duplicate option {key}");
            }
            _ if !argument.starts_with('-') && name.is_none() => name = Some(argument),
            _ => return Ok(false),
        }
    }
    let template = options.get("--template").copied().unwrap_or("react-rust");
    let empty = template == "none";
    if !(template == "react-rust" || packaged && empty)
        || (!packaged && options.contains_key("--template"))
    {
        return Ok(false);
    }
    let skills = options.get("--skills").copied();
    if !packaged && !engine && skills.is_some_and(|choice| choice != "none") {
        anyhow::bail!("Use the packaged CLI for standalone starter with skills");
    }
    if empty {
        ensure!(
            [
                "--config",
                "--design-md",
                "--design-bundle",
                "--brief",
                "--reference"
            ]
            .iter()
            .all(|option| !options.contains_key(option)),
            "Create an empty project with a name and without configuration or a design guide"
        );
        ensure!(
            engine || skills != Some("none"),
            "Select at least one component"
        );
    }
    if empty || !engine {
        crate::components::validate_selection(&manifest()?, skills.unwrap_or("recommended"))?;
    }
    let (mut config, result) = match (name, options.get("--config")) {
        (Some(product), None) => {
            let c = json!({"product":product,"platforms":{"web":true}});
            let r = profile::plan(&c)?;
            (c, r)
        }
        (None, Some(file)) => profile::load(file)?,
        _ => return Ok(false),
    };
    let out = options.get("--out").copied();
    let target = if empty {
        let slug = result["product"].as_str().context("Invalid product")?;
        let target = new_target(out, slug)?;
        fs::create_dir(&target)?;
        target
    } else {
        let slug = result["product"].as_str().context("Invalid product")?;
        new_target(out, slug)?;
        let selection = design::plan(
            &mut config,
            init,
            options.get("--design-md").copied(),
            options.get("--brief").copied(),
            options.get("--reference").copied(),
        )?;
        let result = profile::plan(&config)?;
        create(
            config,
            result,
            out,
            selection,
            options.get("--design-bundle").copied(),
            skills,
            engine,
        )?
    };
    if empty || (packaged && !engine && skills != Some("none")) {
        apply_components(&target, engine, skills)?;
    }
    if !empty && install {
        setup(&target)?;
    }
    Ok(true)
}

pub fn native(args: &[String], packaged: bool) -> Result<bool> {
    create_or_init(args, packaged, false)
}

pub fn extra(args: &[String]) -> Result<bool> {
    match args {
        [command, brief] if command == "suggest" => {
            design::show_suggestions(brief)?;
            Ok(true)
        }
        [command, rest @ ..] if command == "init" => create_or_init(rest, false, true),
        _ => Ok(false),
    }
}

#[cfg(all(test, harness_checkout))]
mod tests {
    use super::*;

    #[test]
    fn empty_creation_installs_selected_skills_without_workflow_files() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let target = fixture.path().join("skills-only");
        let target_arg = target.to_str().context("Expected a UTF-8 test path")?;
        let args = [
            "skills-only",
            "--out",
            target_arg,
            "--template",
            "none",
            "--no-engine",
            "--skills",
            "rust-patterns",
        ];
        assert!(native(&args.map(str::to_owned), true)?);
        assert!(
            target
                .join(".agents/skills/broccoli-rust-patterns/SKILL.md")
                .is_file()
        );
        assert!(!target.join(".agents/scripts").exists());
        assert!(!target.join("package.json").exists());
        assert!(!target.join("ROADMAP.md").exists());
        let inventory: V =
            serde_json::from_slice(&fs::read(target.join(".broccoli/install.json"))?)?;
        assert_eq!(inventory["engine"], false);
        assert_eq!(inventory["skills"], "rust-patterns");
        Ok(())
    }

    #[test]
    fn rejects_empty_and_unknown_component_selections_before_creating_target() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let target = fixture.path().join("invalid-selection");
        let target_arg = target.to_str().context("Expected a UTF-8 test path")?;
        for choice in ["none", "unknown-skill"] {
            let args = [
                "invalid-selection",
                "--out",
                target_arg,
                "--template",
                "none",
                "--no-engine",
                "--skills",
                choice,
            ];
            assert!(native(&args.map(str::to_owned), true).is_err());
            assert!(!target.exists());
        }
        Ok(())
    }
}
