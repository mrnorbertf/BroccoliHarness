mod adopt;
mod adopted;
mod artifacts;
mod check_runner;
mod client;
mod components;
mod dashboard;
mod design;
mod design_bundle;
mod distribution;
mod extension;
mod feedback;
mod generator;
mod plan;
mod preflight;
mod profile;
mod registry;
mod report;
mod revision;
mod roadmap;
mod upgrade;
mod verification;
mod wizard;
mod workflow;
#[cfg(harness_checkout)]
mod workspace;
mod worktree;
use anyhow::{Result, ensure};
use std::{env, path::Path, process::ExitCode};

const GENERATOR_USAGE: &str = r#"pnpm broccoli suggest "Product brief"
pnpm broccoli init SLUG|--config FILE [--out DIR] [--brief TEXT | --design-md FILE]
pnpm broccoli create SLUG|--config FILE [--skills IDS] [--no-engine] [--out DIR] [--brief TEXT --reference ID | --design-md FILE]
pnpm broccoli plan FILE
pnpm broccoli upgrade PATH [--resume-workflows] [--dry-run]
pnpm broccoli validate [--project PATH]
pnpm broccoli inspect workflow NAME [--project PATH]
pnpm broccoli add TYPE NAME [OPTIONS] [--project PATH]
init prompts for design, logo, icons and landing page. create runs without prompts."#;

const HELP: &str = r#"Broccoli · workflow tools for coding agents

  broccoli                         guided installation in a terminal
  broccoli init [--no-engine] [--skills recommended|none|ID,ID] [--yes] [--agents codex,claude,cursor,other] [--profile recommended|minimal|custom]
  broccoli create NAME [--template react-rust|none] [--no-engine] [--skills recommended|none|ID,ID] [--out DIR] [--no-install]
  broccoli skills
  broccoli update [--engine|--no-engine] [--skills recommended|none|ID,ID] [--resume-workflows] [--dry-run]
  broccoli doctor [--fix]
  broccoli dashboard [--port 4317]
  broccoli uninstall --yes

With --profile custom use --checks lint,test,build to choose existing package scripts.
Run inside the target repository. Use --dry-run with init, update or uninstall.
Use --design-bundle DIR on create or init for local Refero sources and optional owner overrides.
The generator also accepts --config FILE, --design-md FILE and --brief TEXT --reference ID."#;

fn main() -> ExitCode {
    match dispatch(env::args().skip(1).collect()) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
fn dispatch(args: Vec<String>) -> Result<u8> {
    // Read-only project commands need no extracted generator payload.
    let _distribution = match args.first().map(String::as_str) {
        Some(
            "workflow"
            | "roadmap"
            | "artifacts"
            | "plan"
            | "profile"
            | "adaptive-runtime"
            | "preflight"
            | "check-runner"
            | "verification-candidate"
            | "--version"
            | "-v"
            | "-V"
            | "help"
            | "-h"
            | "--help",
        ) => None,
        _ => distribution::prepare()?,
    };
    let args = match wizard::choose(&args)? {
        Some(selected) if selected.is_empty() => return Ok(0),
        Some(selected) => selected,
        None => args,
    };
    let (cmd, tail) = args
        .split_first()
        .map(|(a, b)| (a.as_str(), b))
        .unwrap_or(("", &[]));
    match cmd {
        "init" | "update" | "doctor" | "uninstall" if adopt::run(&args)? => {}
        "roadmap" => roadmap::run(tail)?,
        "artifacts" => artifacts::run(tail)?,
        "plan" => plan::run(tail)?,
        "workflow" => ensure!(
            workflow::native(tail)?,
            "Invalid workflow command or arguments. See .agents/CONTEXT.md"
        ),
        "profile" => profile::run(tail)?,
        "generator" if tail.is_empty() || tail.first().is_some_and(|v| v == "--help") => {
            println!("{GENERATOR_USAGE}")
        }
        "generator" if tail.first().is_some_and(|v| v == "plan") && tail.len() == 2 => println!(
            "{}",
            serde_json::to_string_pretty(&profile::load(&tail[1])?.1)?
        ),
        "generator"
            if tail.first().is_some_and(|v| v == "create")
                && generator::native(&tail[1..], false)? => {}
        "create" if generator::native(tail, true)? => {}
        "skills" if tail.is_empty() && generator::root()?.join("templates/files.txt").is_file() => {
            generator::skills()?
        }
        "feedback" if generator::root()?.join("scripts/feedback.mjs").is_file() => {
            return feedback::run(tail);
        }
        "feedback" => feedback::run_local(tail)?,
        "preflight" => return preflight::run(tail),
        "roles" | "roles:check" => registry::roles(tail)?,
        "skills" | "skills:check" => registry::skills(tail)?,
        "role-updates" | "roles:updates" => return registry::updates(true, tail),
        "skill-updates" | "skills:updates" => return registry::updates(false, tail),
        "extension-cli" => extension::run(tail, &env::current_dir()?)?,
        "validate" | "inspect" | "add" => extensions(&args)?,
        "generator"
            if matches!(
                tail.first().map(String::as_str),
                Some("validate" | "inspect" | "add")
            ) =>
        {
            extensions(tail)?
        }
        #[cfg(harness_checkout)]
        "workspace" => workspace::run(tail)?,
        "dashboard-local" => dashboard::run(tail)?,
        "dashboard" => {
            ensure!(
                Path::new(".agents/managed.json").is_file()
                    || Path::new("templates/files.txt").is_file()
                    || Path::new(".broccoli/install.json").is_file(),
                "Run broccoli init first"
            );
            if let Some(body) = upgrade::local(Path::new("."), ".broccoli/install.json")? {
                let inventory: serde_json::Value = serde_json::from_slice(&body)?;
                ensure!(
                    inventory["format"] == 1 && inventory["engine"] != false,
                    "Dashboard requires the workflow engine"
                );
            }
            let dist = distribution::source()?;
            dashboard::run_public(tail, &dist.path().join(".agents/dashboard/dist"))?;
        }
        "verification-candidate" if tail.is_empty() => return check_runner::focused_candidate(),
        "adaptive-runtime" => client::run(tail)?,
        "check-runner" => return check_runner::run(tail),
        "generator"
            if tail.first().is_some_and(|arg| arg == "upgrade") && upgrade::run(&tail[1..])? => {}
        "generator" if generator::extra(tail)? => {}
        "generator" => anyhow::bail!("{GENERATOR_USAGE}"),
        "pack:cli" => distribution::pack(tail)?,
        "--version" | "-V" | "-v" => println!("{}", generator::version()?),
        "" | "help" | "--help" | "-h" => println!("{HELP}"),
        _ => anyhow::bail!("Broccoli · {HELP}"),
    }
    Ok(0)
}
fn extensions(args: &[String]) -> Result<()> {
    let mut root = env::current_dir()?;
    let mut cmd = args;
    if let Some(i) = args.iter().position(|s| s == "--project") {
        ensure!(
            i + 2 == args.len() && !args[i + 1].is_empty(),
            "Expected --project PATH"
        );
        root = root.join(&args[i + 1]);
        cmd = &args[..i];
    }
    extension::run(cmd, &root)
}
