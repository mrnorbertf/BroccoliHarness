use anyhow::{Context, Result, bail, ensure};
use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use serde_json::{Value, json};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

type Lane = Vec<Step>;
type Batch = Vec<Lane>;
type Batches = Vec<Batch>;

macro_rules! regex {
    ($pattern:literal) => {{
        static RE: OnceLock<Regex> = OnceLock::new();
        #[allow(clippy::regex_creation_in_loops)]
        let regex = RE.get_or_init(|| Regex::new($pattern).expect("valid check regex"));
        regex
    }};
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reporter {
    Cargo,
    CargoRequired,
    Vitest,
    Playwright,
    Node,
    Workspace,
    AdoptedJs,
    Pytest,
    Unittest,
}

#[derive(Clone)]
struct Step {
    name: String,
    file: String,
    args: Vec<String>,
    reporter: Option<Reporter>,
    budget: Option<(u64, u64)>,
    cheap: bool,
    markdown: Option<Vec<String>>,
}

fn command(name: &str, file: &str, args: &[&str]) -> Step {
    Step {
        name: name.to_owned(),
        file: file.to_owned(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        reporter: None,
        budget: None,
        cheap: false,
        markdown: None,
    }
}

impl Step {
    fn cheap(mut self) -> Self {
        self.cheap = true;
        self
    }
    fn report(mut self, reporter: Reporter) -> Self {
        self.reporter = Some(reporter);
        self
    }
}

fn artifact(pkg: &Value) -> Step {
    if pkg["scripts"]["spec:validate"].is_string() && pkg["scripts"]["artifacts:validate"].is_null()
    {
        return command(
            "Artifacts",
            "node",
            &[".agents/scripts/artifacts.mjs", "validate"],
        )
        .cheap();
    }
    command("Artifacts", "pnpm", &["artifacts:validate"]).cheap()
}

fn roadmap(npm: bool) -> Step {
    if npm {
        command("Roadmap", "npm", &["run", "roadmap", "--", "check"]).cheap()
    } else {
        command("Roadmap", "pnpm", &["roadmap", "check"]).cheap()
    }
}

fn product_checks() -> Batch {
    vec![
        vec![command("Product profile", "pnpm", &["plan"]).cheap()],
        vec![command("Workflow rules", "pnpm", &["workflow", "check"]).cheap()],
    ]
}

fn rust_format() -> Step {
    command("Rust format", "cargo", &["fmt", "--all", "--", "--check"]).cheap()
}

fn rust() -> Batch {
    vec![
        vec![rust_format()],
        vec![
            command(
                "Rust Clippy",
                "cargo",
                &[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--locked",
                    "--",
                    "-D",
                    "warnings",
                ],
            ),
            command("Rust tests", "cargo", &["test", "--workspace", "--locked"])
                .report(Reporter::Cargo),
        ],
    ]
}

fn harness_native_tests() -> Step {
    command(
        HARNESS_NATIVE_TESTS,
        "cargo",
        &[
            "test",
            "--locked",
            "--manifest-path",
            ".agents/cli/Cargo.toml",
            "--target-dir",
            "target/broccoli-cli",
        ],
    )
    .report(Reporter::CargoRequired)
}

const HARNESS_NATIVE_TESTS: &str = "Rust tests";

fn web() -> Step {
    command("Web checks", "pnpm", &["--filter", "web", "check"]).report(Reporter::Vitest)
}

fn browser_builds() -> Batch {
    vec![
        vec![command("Web build", "pnpm", &["--filter", "web", "build"])],
        vec![command("API build", "cargo", &["build", "--locked"])],
    ]
}

fn playwright() -> Step {
    command("Playwright", "pnpm", &["exec", "playwright", "test"]).report(Reporter::Playwright)
}

fn native_suite(name: &str, args: &[&str]) -> Step {
    let mut step = harness_native_tests();
    step.name = name.to_owned();
    step.args.extend(args.iter().map(|v| (*v).to_owned()));
    step
}

fn workspace(native: bool) -> Batch {
    vec![
        vec![if native {
            native_suite("Workspace tests", &["--bin", "broccoli", "workspace::"])
        } else {
            command("Workspace tests", "pnpm", &["workspace:test"]).report(Reporter::Workspace)
        }],
        vec![command("Workspace build", "pnpm", &["workspace:build"])],
    ]
}

fn markdown_step(files: Vec<String>) -> Step {
    let mut step = command("Markdown", "", &[]).cheap();
    step.markdown = Some(files);
    step
}

fn files_from(value: Option<&str>) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let paths: Value = serde_json::from_str(value)?;
    let mut files = IndexSet::new();
    for path in paths
        .as_array()
        .context("Expected relative verification file paths")?
    {
        let path = path
            .as_str()
            .context("Expected relative verification file paths")?;
        ensure!(
            !path.is_empty()
                && !Path::new(path).is_absolute()
                && !path.contains('\0')
                && !path.split(['/', '\\']).any(|component| component == ".."),
            "Expected relative verification file paths"
        );
        files.insert(path.to_owned());
    }
    Ok(files.into_iter().collect())
}

fn collect_docs(root: &Path, dir: &str, files: &mut IndexSet<String>) -> Result<()> {
    let mut entries = fs::read_dir(root.join(dir))?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let file = format!("{dir}/{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_docs(root, &file, files)?;
        } else if kind.is_file() && file.ends_with(".md") {
            files.insert(file);
        }
    }
    Ok(())
}

fn documentation(root: &Path) -> Result<IndexSet<String>> {
    let mut files = ["README.md", "ROADMAP.md", "CHANGELOG.md"]
        .into_iter()
        .filter(|name| root.join(name).exists())
        .map(str::to_owned)
        .collect();
    for dir in ["docs", "changes"] {
        let path = root.join(dir);
        if path.exists() && path.canonicalize()?.starts_with(root) {
            collect_docs(root, dir, &mut files)?;
        }
    }
    Ok(files)
}

fn decode_uri(encoded: &str) -> Result<String> {
    let mut bytes = Vec::new();
    let mut offset = 0;
    while offset < encoded.len() {
        if encoded.as_bytes()[offset] != b'%' {
            bytes.push(encoded.as_bytes()[offset]);
            offset += 1;
            continue;
        }
        let escape = encoded
            .get(offset + 1..offset + 3)
            .context("URI malformed")?;
        let byte = u8::from_str_radix(escape, 16).context("URI malformed")?;
        if b";,/?:@&=+$#".contains(&byte) {
            bytes.extend_from_slice(&encoded.as_bytes()[offset..offset + 3]);
        } else {
            bytes.push(byte);
        }
        offset += 3;
    }
    String::from_utf8(bytes).context("URI malformed")
}

fn markdown(root: &Path, files: &[String]) -> Result<()> {
    for file in files {
        let path = root.join(file);
        if !file.to_ascii_lowercase().ends_with(".md") || !path.exists() {
            continue;
        }
        ensure!(
            path.canonicalize()?.starts_with(root),
            "{file} resolves outside the checkout"
        );
        let source = fs::read_to_string(&path)?;
        ensure!(
            !source.contains('\0') && !regex!(r"(?m)^(?:<{7}|>{7})(?: |$)").is_match(&source),
            "{file} contains invalid text or merge conflict markers"
        );
        let mut fence: Option<&str> = None;
        for line in source.lines() {
            let delimiter = regex!(r"^\s*(`{3,}|~{3,})")
                .captures(line)
                .and_then(|value| value.get(1))
                .map(|value| value.as_str());
            if let Some(delimiter) = delimiter {
                if let Some(start) = fence {
                    if delimiter.starts_with(start) {
                        fence = None;
                    }
                } else {
                    fence = Some(delimiter);
                }
                continue;
            }
            if fence.is_some() {
                continue;
            }
            let prose = regex!(r"`+[^`]*`+").replace_all(line, "");
            for link in regex!(r"\]\((<[^>]+>|[^)\s]+)").captures_iter(&prose) {
                let raw = link[1]
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .split(['?', '#'])
                    .next()
                    .unwrap_or_default();
                let target = decode_uri(raw)?;
                if target.is_empty()
                    || Path::new(&target).is_absolute()
                    || regex!(r"(?i-u)^[a-z][a-z\d+.-]*:").is_match(&target)
                    || !target.to_ascii_lowercase().ends_with(".md")
                {
                    continue;
                }
                let destination = path.parent().unwrap_or(root).join(&target);
                ensure!(
                    destination
                        .canonicalize()
                        .is_ok_and(|real| real.starts_with(root))
                        || crate::registry::packaged_skill_link(
                            root,
                            file,
                            source.as_bytes(),
                            &target,
                        )?,
                    "{file} has an unavailable Markdown link to {target}"
                );
            }
        }
    }
    Ok(())
}

fn package(root: &Path) -> Result<Value> {
    let path = root.join("package.json");
    if path.exists() {
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    } else {
        Ok(json!({}))
    }
}

fn external_profile(root: &Path) -> Result<Option<Value>> {
    let path = root.join(".broccoli/checks.json");
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_slice(&fs::read(path)?)?))
}

fn list(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .filter(|list| !list.is_empty())
        .map(Vec::as_slice)
        .context("Expected non-empty npm check list")
}

fn npm_step(pkg: &Value, profile: &Value, name: &str) -> Result<Step> {
    ensure!(
        regex!(r"^[a-z][a-z0-9:-]*$").is_match(name)
            && !["check", "check:ci", "check:project", "check:ci:project"].contains(&name)
            && pkg["scripts"][name]
                .as_str()
                .is_some_and(|script| !script.trim().is_empty()
                    && !script.contains("check-runner.mjs")
                    && !regex!(r"\.agents/cli/run\.sh\s+check-runner(?:\s|$)").is_match(script)),
        "Unknown npm check script or recursive check {name}"
    );
    let mut step = command(name, "npm", &["run", name]);
    if let Some(reporter) = profile["reporters"]
        .get(name)
        .filter(|reporter| !reporter.is_null())
    {
        step.args.push("--".to_owned());
        step.reporter = match reporter.as_str() {
            Some("vitest") => Some(Reporter::Vitest),
            Some("playwright") => Some(Reporter::Playwright),
            _ => bail!("Unknown test reporter for {name}"),
        };
    }
    Ok(step)
}

fn npm_batches(
    pkg: &Value,
    profile: &Value,
    mode: &str,
    groups: &[String],
    markdown: Step,
) -> Result<Batches> {
    ensure!(
        !profile.is_null(),
        "Missing .broccoli/checks.json or legacy package.json broccoliChecks"
    );
    let mut validation = artifact(pkg);
    if validation.file != "node" {
        validation = npm_step(pkg, profile, "artifacts:validate")?.cheap();
        validation.name = "Artifacts".to_owned();
    }
    let mut docs = vec![vec![validation], vec![roadmap(true)]];
    if markdown
        .markdown
        .as_ref()
        .is_some_and(|files| !files.is_empty())
    {
        docs.push(vec![markdown]);
    }
    let mut batches = vec![docs];
    if matches!(mode, "check" | "ci") {
        if mode == "ci" {
            for key in profile["requireUnset"].as_array().into_iter().flatten() {
                let key = key.as_str().context("Invalid checks.json requireUnset")?;
                ensure!(
                    env::var_os(key).is_none(),
                    "Full CI requires {key} to be unset"
                );
            }
        }
        let mut seen = IndexSet::from(["artifacts:validate", "Artifacts", "Roadmap"]);
        if batches[0].len() == 3 {
            seen.insert("Markdown");
        }
        for batch in list(&profile[mode])? {
            let mut lanes = Vec::new();
            for lane in list(batch)? {
                let mut steps = Vec::new();
                for value in list(lane)? {
                    let script = value.as_str().context("Expected a script name")?;
                    ensure!(seen.insert(script), "Duplicate npm check {script}");
                    steps.push(npm_step(pkg, profile, script)?);
                }
                lanes.push(steps);
            }
            batches.push(lanes);
        }
        return Ok(batches);
    }
    ensure!(
        mode == "quick" || (mode == "focused" && !groups.is_empty()),
        "Unknown mode or missing focused check group"
    );
    if mode == "quick" || groups.iter().any(|group| group != "docs") {
        batches.push(vec![
            vec![npm_step(pkg, profile, "plan")?.cheap()],
            vec![command("Workflow rules", "npm", &["run", "workflow", "--", "check"]).cheap()],
        ]);
    }
    for group in groups.iter().map(String::as_str).collect::<IndexSet<_>>() {
        if group == "docs" {
            continue;
        }
        ensure!(
            matches!(group, "web" | "browser" | "rust"),
            "Unknown npm check group"
        );
        let lane = list(&profile[mode][group])?
            .iter()
            .map(|script| {
                npm_step(
                    pkg,
                    profile,
                    script.as_str().context("Expected a script name")?,
                )
            })
            .collect::<Result<Lane>>()?;
        batches.push(vec![lane]);
    }
    Ok(batches)
}

fn adopted(root: &Path, mode: &str) -> Result<Batches> {
    let checks = crate::preflight::adopted_checks(root)?
        .filter(|checks| !checks.is_empty())
        .context("No native checks configured in .broccoli/adoption.json.")?;
    ensure!(
        matches!(mode, "quick" | "ci"),
        "Unsupported adopted check mode"
    );
    let pkg = package(root)?;
    let mut lane = Vec::new();
    for args in checks {
        let name = args.join(" ");
        let file = &args[0];
        let refs = args.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
        let mut step = command(&name, file, &refs);
        if file == "cargo" {
            step.name = "Rust tests".to_owned();
            step.reporter = Some(Reporter::CargoRequired);
        } else if file == "python3" && refs.get(1) == Some(&"pytest") {
            step.reporter = Some(Reporter::Pytest);
        } else if file == "python3" && refs.get(1) == Some(&"unittest") {
            step.reporter = Some(Reporter::Unittest);
        } else if refs.first() == Some(&"run")
            && refs.get(1).is_some_and(|script| {
                pkg["scripts"][script]
                    .as_str()
                    .is_some_and(|script| regex!(r"(?:^|\s)node\s+--test\b").is_match(script))
            })
        {
            step.reporter = Some(Reporter::AdoptedJs);
        }
        lane.push(step);
    }
    Ok(vec![vec![lane]])
}

fn module_script(step: &Step) -> Option<&str> {
    if !matches!(step.file.as_str(), "npm" | "pnpm") || step.args.first()?.as_str() != "run" {
        return None;
    }
    step.args
        .get(1)
        .map(String::as_str)
        .filter(|name| name.starts_with("test:module:"))
}

fn product_ci_inventory(root: &Path, pkg: &Value) -> Result<Batches> {
    // npm CI is self-contained. pnpm runs check before ci. Keep their original
    // batch and lane boundaries so reporters and serial ordering stay intact.
    let mut batches = Vec::new();
    if !pkg["packageManager"]
        .as_str()
        .is_some_and(|v| v.starts_with("npm@"))
    {
        batches.extend(check_inventory(root, "product", "check", &[])?);
    }
    batches.extend(check_inventory(root, "product", "ci", &[])?);
    Ok(batches)
}

fn validate_module_inventory<'a>(pkg: &'a Value, batches: &Batches) -> Result<IndexSet<&'a str>> {
    let mut scripts = IndexSet::new();
    for name in pkg["scripts"]
        .as_object()
        .context("Missing package scripts")?
        .keys()
    {
        if name.starts_with("test:module:") {
            ensure!(
                regex!(r"^test:module:[a-z][a-z0-9-]*:(unit|contract|browser)$").is_match(name),
                "Invalid module script {name}"
            );
            scripts.insert(name.as_str());
        }
    }
    let mut missing = scripts.clone();
    for step in batches.iter().flatten().flatten() {
        if let Some(name) = module_script(step) {
            ensure!(
                missing.shift_remove(name),
                "Duplicate or undeclared module script {name}"
            );
        }
    }
    ensure!(
        missing.is_empty(),
        "Module scripts missing from full CI: {}",
        missing.into_iter().collect::<Vec<_>>().join(", ")
    );
    Ok(scripts.into_iter().filter_map(module_slug).collect())
}

fn module_slug(script: &str) -> Option<&str> {
    script
        .strip_prefix("test:module:")?
        .split_once(':')
        .map(|(slug, _)| slug)
}

fn retain_steps(batches: &mut Batches, keep: impl Fn(&Step) -> bool) {
    for batch in &mut *batches {
        for lane in &mut *batch {
            lane.retain(&keep);
        }
        batch.retain(|lane| !lane.is_empty());
    }
    batches.retain(|batch| !batch.is_empty());
}

fn module_checks(root: &Path, pkg: &Value, selectors: &[String]) -> Result<Batches> {
    ensure!(
        matches!(selectors.len(), 1 | 2),
        "Usage: check-runner product module <slug|--all> [unit|contract|browser]"
    );
    let target = &selectors[0];
    let kind = selectors.get(1);
    let mut batches = product_ci_inventory(root, pkg)?;
    validate_module_inventory(pkg, &batches)?;
    retain_steps(&mut batches, |step| {
        module_script(step).is_some_and(|name| {
            let (slug, suite) = name["test:module:".len()..].split_once(':').unwrap();
            (target == "--all" || target == slug) && kind.is_none_or(|k| k == suite)
        })
    });
    ensure!(
        !batches.is_empty(),
        "No module checks for {}",
        selectors.join(" ")
    );
    Ok(batches)
}

struct ModuleImpact<'a> {
    paths: Vec<&'a str>,
    dependencies: Vec<&'a str>,
}

fn valid_impact_path(path: &str) -> bool {
    regex!(r"^[A-Za-z0-9._@+/-]+$").is_match(path)
        && path
            .strip_suffix('/')
            .unwrap_or(path)
            .split('/')
            .all(|part| !matches!(part, "" | "." | ".."))
}

fn affects_ci(path: &str) -> bool {
    path.starts_with(".agents/")
        || path.starts_with(".broccoli/")
        || path.starts_with(".github/")
        || matches!(
            path.rsplit('/').next().unwrap_or_default(),
            ".gitmodules"
                | "package.json"
                | "Cargo.toml"
                | "Cargo.lock"
                | "pnpm-workspace.yaml"
                | "package-lock.json"
                | "npm-shrinkwrap.json"
                | "yarn.lock"
                | "pnpm-lock.yaml"
                | "bun.lock"
                | "bun.lockb"
                | "rust-toolchain"
                | "rust-toolchain.toml"
        )
}

fn impact_modules<'a>(
    map: &'a Value,
    registered: &IndexSet<&str>,
) -> Result<IndexMap<&'a str, ModuleImpact<'a>>> {
    let map = map
        .as_object()
        .context("Missing or invalid broccoliImpact map")?;
    ensure!(
        !map.is_empty()
            && map.len() == registered.len()
            && map.keys().all(|name| registered.contains(name.as_str())),
        "broccoliImpact modules do not match the full CI module inventory"
    );
    let mut modules = IndexMap::new();
    for (slug, entry) in map {
        ensure!(
            entry.as_object().is_some_and(|fields| fields.len() == 2),
            "Expected paths and dependsOn for module {slug}"
        );
        let paths = entry["paths"]
            .as_array()
            .filter(|paths| !paths.is_empty())
            .with_context(|| format!("Missing paths for module {slug}"))?;
        let paths = paths
            .iter()
            .map(|path| {
                path.as_str()
                    .filter(|path| valid_impact_path(path))
                    .with_context(|| format!("Invalid path for module {slug}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let dependencies = entry["dependsOn"]
            .as_array()
            .with_context(|| format!("Missing dependsOn for module {slug}"))?;
        let dependencies = dependencies
            .iter()
            .map(|provider| {
                provider
                    .as_str()
                    .filter(|provider| registered.contains(*provider))
                    .with_context(|| format!("Unknown provider for module {slug}"))
            })
            .collect::<Result<Vec<_>>>()?;
        modules.insert(
            slug.as_str(),
            ModuleImpact {
                paths,
                dependencies,
            },
        );
    }
    Ok(modules)
}

fn affected_modules<'a>(
    root: &Path,
    pkg: &'a Value,
    batches: &Batches,
    base: &str,
) -> Result<(IndexSet<&'a str>, Vec<String>)> {
    let paths = crate::revision::affected_paths(root, base)?;
    let registered = validate_module_inventory(pkg, batches)?;
    let modules = impact_modules(&pkg["broccoliImpact"], &registered)?;
    let mut selected = IndexSet::new();
    let mut reasons = Vec::new();
    for path in &paths {
        ensure!(valid_impact_path(path), "Unsupported changed path");
        ensure!(!affects_ci(path), "Check input changed: {path}");
        let mut owned = false;
        for (&slug, module) in &modules {
            if module
                .paths
                .iter()
                .any(|owner| path == owner || (owner.ends_with('/') && path.starts_with(owner)))
            {
                owned = true;
                selected.insert(slug);
                reasons.push(format!("Affected {slug} <- {path}"));
            }
        }
        ensure!(owned, "Unowned path: {path}");
    }

    let mut next = 0;
    while let Some(&provider) = selected.get_index(next) {
        for (&consumer, module) in &modules {
            if module.dependencies.contains(&provider) && selected.insert(consumer) {
                reasons.push(format!("Affected {consumer} -> {provider}"));
            }
        }
        next += 1;
    }
    Ok((selected, reasons))
}

fn affected_checks(root: &Path, pkg: &Value, args: &[String]) -> Result<Batches> {
    ensure!(
        args.len() == 1,
        "Usage: check-runner product affected <base>"
    );
    let mut batches = product_ci_inventory(root, pkg)?;
    match affected_modules(root, pkg, &batches, &args[0]) {
        Ok((selected, reasons)) => {
            for reason in reasons {
                println!("{reason}");
            }
            retain_steps(&mut batches, |step| {
                module_script(step)
                    .and_then(module_slug)
                    .is_some_and(|slug| selected.contains(slug))
            });
        }
        Err(reason) => println!("Full CI: {reason}"),
    }
    Ok(batches)
}

fn check_inventory(root: &Path, project: &str, mode: &str, groups: &[String]) -> Result<Batches> {
    if project == "adopted" {
        return adopted(root, mode);
    }
    ensure!(
        matches!(project, "harness" | "product"),
        "Expected harness or product"
    );
    let product = project == "product";
    let pkg = if product { package(root)? } else { json!({}) };
    if mode == "module" {
        ensure!(product, "Module checks require a product");
        return module_checks(root, &pkg, groups);
    }
    if mode == "affected" {
        ensure!(product, "Affected checks require a product");
        return affected_checks(root, &pkg, groups);
    }
    let native = !product && root.join(".agents/cli/src/workspace/mod.rs").is_file();
    let external = if product {
        external_profile(root)?
    } else {
        None
    };
    let npm = pkg["packageManager"]
        .as_str()
        .is_some_and(|manager| manager.starts_with("npm@"));
    let changed = env::var("BROCCOLI_DOC_FILES").ok().or_else(|| {
        (mode == "quick")
            .then(|| env::var("BROCCOLI_QUICK_FILES").ok())
            .flatten()
    });
    let changed_docs = files_from(changed.as_deref())?
        .into_iter()
        .filter(|file| file.ends_with(".md"))
        .collect::<Vec<_>>();
    let all_docs = mode == "check"
        || (npm && mode == "ci")
        || changed_docs.iter().any(|file| !root.join(file).exists());
    let mut files = if all_docs {
        documentation(root)?
    } else {
        IndexSet::new()
    };
    files.extend(changed_docs);
    let has_docs = !files.is_empty();
    let markdown = markdown_step(files.into_iter().collect());
    if npm {
        return npm_batches(
            &pkg,
            external.as_ref().unwrap_or(&pkg["broccoliChecks"]),
            mode,
            groups,
            markdown,
        );
    }
    let docs = vec![
        vec![artifact(&pkg)],
        vec![roadmap(false)],
        vec![markdown.clone()],
    ];
    if matches!(mode, "check" | "ci") {
        let mut batches = if mode == "check" {
            let mut first = vec![vec![artifact(&pkg)]];
            if has_docs {
                first.push(vec![markdown]);
            }
            let tests = if product {
                let mut tests = product_checks();
                tests.extend(rust());
                tests.push(vec![web()]);
                tests
            } else {
                let mut tests = if native {
                    vec![
                        vec![native_suite(HARNESS_NATIVE_TESTS, &["--test", "*"])],
                        vec![native_suite(
                            "Harness tests",
                            &["--bin", "broccoli", "--", "--skip", "workspace::"],
                        )],
                    ]
                } else {
                    vec![
                        vec![
                            command("Harness tests", "node", &["--test", "tests/*.test.mjs"])
                                .report(Reporter::Node),
                        ],
                        vec![harness_native_tests()],
                    ]
                };
                tests.extend(workspace(native));
                tests
            };
            vec![first, tests]
        } else if product {
            let mut builds = vec![vec![command(
                "Dashboard build",
                "pnpm",
                &["dashboard:build"],
            )]];
            builds.extend(browser_builds());
            vec![builds, vec![vec![playwright()]]]
        } else if native {
            vec![vec![vec![native_suite(
                "Generated project and browser",
                &["--test", "bootstrap", "--", "--ignored", "--nocapture"],
            )]]]
        } else {
            vec![vec![vec![command(
                "Generated project and browser",
                "node",
                &["tests/bootstrap.mjs"],
            )]]]
        };
        if let Some(scripts) = external.as_ref().and_then(|config| config[mode].as_array()) {
            let mut lane = Vec::new();
            for value in scripts {
                let name = value.as_str().context("Expected a script name")?;
                lane.push(command(&format!("Project {name}"), "pnpm", &["run", name]));
            }
            batches.push(vec![lane]);
        }
        if !product {
            for step in batches.iter_mut().flatten().flatten() {
                step.budget = harness_budget(&step.name);
            }
        }
        return Ok(batches);
    }
    if mode == "quick" {
        ensure!(
            groups
                .iter()
                .all(|group| product && matches!(group.as_str(), "web" | "rust")),
            "Unknown quick check group"
        );
        let files = files_from(env::var("BROCCOLI_QUICK_FILES").ok().as_deref())?;
        let web_files = files
            .iter()
            .filter(|file| {
                regex!(r"(?i)^apps/web/src/.+\.(?:[cm]?[jt]sx?|jsonc?|css)$").is_match(file)
            })
            .filter_map(|file| file.strip_prefix("apps/web/"));
        let mut batch = docs;
        if product {
            batch.extend(product_checks());
        }
        if groups.iter().any(|group| group == "web") && web_files.clone().next().is_some() {
            let mut lint = command(
                "Web lint",
                "pnpm",
                &["--filter", "web", "exec", "biome", "check"],
            );
            lint.args.extend(web_files.map(str::to_owned));
            batch.push(vec![lint]);
        }
        if groups.iter().any(|group| group == "rust") {
            batch.push(vec![rust_format()]);
        }
        return Ok(vec![batch]);
    }
    ensure!(mode == "focused", "Unknown check mode");
    ensure!(!groups.is_empty(), "Unknown or missing focused check group");
    let mut lanes = Vec::new();
    for group in groups.iter().map(String::as_str).collect::<IndexSet<_>>() {
        lanes.extend(match group {
            "docs" => docs.clone(),
            "web" if product => vec![vec![web()]],
            "rust" if product => rust(),
            "browser" if product => browser_builds(),
            "workspace" if !product => workspace(native),
            _ => bail!("Unknown or missing focused check group"),
        });
    }
    if product && groups.iter().any(|group| group != "docs") {
        lanes.extend(product_checks());
    }
    let (cheap, expensive): (Batch, Batch) = lanes
        .into_iter()
        .partition(|lane| lane.iter().all(|step| step.cheap));
    let mut batches = vec![cheap, expensive];
    if groups.iter().any(|group| group == "browser") {
        batches.push(vec![vec![playwright()]]);
    }
    Ok(batches)
}

const PYTEST_PLUGIN: &str = r#"
import json
import os
import pytest

def pytest_configure(config):
    config.addinivalue_line("markers", "broccoli(task, title): Broccoli acceptance scenario")

@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_makereport(item, call):
    outcome = yield
    report = outcome.get_result()
    marker = item.get_closest_marker("broccoli")
    if report.when == "call" and report.passed and not hasattr(report, "wasxfail"):
        with open(os.environ["BROCCOLI_PYTEST_REPORT"], "a", encoding="utf-8") as output:
            output.write(json.dumps({"passed": 1}) + "\n")
            if marker and len(marker.args) == 2 and all(isinstance(value, str) for value in marker.args):
                task, title = marker.args
                output.write(json.dumps("[" + task + "] " + title) + "\n")
"#;

struct Evidence {
    kind: Reporter,
    ids: Vec<String>,
    dir: tempfile::TempDir,
    file: PathBuf,
}

fn evidence(step: &Step, root: &Path, scenario: Option<&str>) -> Result<Option<Evidence>> {
    let Some(kind) = step.reporter.filter(|kind| *kind != Reporter::Unittest) else {
        return Ok(None);
    };
    let native = matches!(
        kind,
        Reporter::CargoRequired | Reporter::AdoptedJs | Reporter::Pytest
    );
    let mut ids = scenario.unwrap_or("").splitn(33, ',').collect::<Vec<_>>();
    if ids.len() > 32
        || !ids
            .iter()
            .all(|id| regex!(r"^[a-z][a-z0-9-]{0,62}$").is_match(id))
    {
        ids.clear();
    }
    // Invalid scenario metadata disables attribution only. Native runners
    // still have to report at least one passing test.
    if !native && ids.is_empty() {
        return Ok(None);
    }
    if kind == Reporter::Workspace
        && package(root)?["scripts"]["workspace:test"] != "node --test workspace/tests/*.test.mjs"
    {
        return Ok(None);
    }
    let dir = tempfile::Builder::new()
        .prefix("broccoli-test-results-")
        .tempdir()?;
    let file = dir.path().join("results");
    Ok(Some(Evidence {
        kind,
        ids: ids.into_iter().map(str::to_owned).collect(),
        dir,
        file,
    }))
}

fn command_for(step: &Step, root: &Path, evidence: Option<&Evidence>) -> Result<Command> {
    let mut cmd = Command::new(&step.file);
    // Only the checkout's own release runner can opt the process fixtures
    // into the executable that was just built by run.sh.
    #[cfg(harness_checkout)]
    if step.reporter == Some(Reporter::CargoRequired)
        && matches!(
            step.name.as_str(),
            HARNESS_NATIVE_TESTS
                | "Harness tests"
                | "Workspace tests"
                | "Generated project and browser"
        )
    {
        let release = root.join("target/broccoli-cli/release/broccoli");
        cmd.env_remove("BROCCOLI_TEST_RELEASE");
        if env::current_exe()? == release {
            cmd.env("BROCCOLI_TEST_RELEASE", "1");
        }
    }
    if evidence
        .is_none_or(|evidence| !matches!(evidence.kind, Reporter::Node | Reporter::Workspace))
    {
        cmd.args(&step.args);
    }
    if let Some(evidence) = evidence {
        let file = evidence.file.to_string_lossy();
        // The existing JavaScript reporter remains the test framework adapter.
        // The runner, process orchestration, validation and result parsing are native.
        let reporter = root.join(".agents/scripts/test-results.mjs");
        let reporter = if matches!(
            evidence.kind,
            Reporter::Node | Reporter::Workspace | Reporter::AdoptedJs
        ) && !reporter.is_file()
        {
            let bundled = evidence.dir.path().join("test-results.mjs");
            fs::write(&bundled, include_str!("../../scripts/test-results.mjs"))?;
            bundled
        } else {
            reporter
        };
        match evidence.kind {
            Reporter::Cargo | Reporter::CargoRequired => {
                if !step.args.iter().any(|s| s == "--") {
                    cmd.arg("--");
                }
                cmd.args(["--format", "pretty"])
                    .env_remove("RUST_TEST_NOCAPTURE");
            }
            Reporter::Vitest => {
                let custom = evidence.dir.path().join("vitest-reporter.mjs");
                let destination = serde_json::to_string(file.as_ref())?;
                fs::write(
                    &custom,
                    format!(
                        r#"import {{ appendFileSync }} from "node:fs";
export default class ScenarioReporter {{
    onTestCaseResult(test) {{
        if (test.result().state === "passed" && !test.options.fails)
            appendFileSync({destination}, JSON.stringify(test.name) + "\n");
    }}
}}
"#
                    ),
                )?;
                cmd.arg("--reporter=default")
                    .arg(format!("--reporter={}", custom.display()));
            }
            Reporter::Playwright => {
                cmd.arg("--reporter=list,json")
                    .env("PLAYWRIGHT_JSON_OUTPUT_FILE", &evidence.file)
                    .env_remove("PLAYWRIGHT_JSON_ONLY_FAILURES");
            }
            Reporter::AdoptedJs => {
                let reporter = serde_json::to_string(reporter.to_string_lossy().as_ref())?;
                let file = serde_json::to_string(file.as_ref())?;
                let existing = env::var("NODE_OPTIONS").unwrap_or_default();
                let options = format!(
                    "{existing} --test-reporter=spec --test-reporter-destination=stdout --test-reporter={reporter} --test-reporter-destination={file}"
                );
                cmd.env_remove("NODE_TEST_CONTEXT")
                    .env("NODE_OPTIONS", options.trim());
            }
            Reporter::Pytest => {
                fs::write(
                    evidence.dir.path().join("broccoli_pytest_results.py"),
                    PYTEST_PLUGIN,
                )?;
                let original = env::var_os("PYTHONPATH").unwrap_or_default();
                let paths = std::iter::once(evidence.dir.path().to_owned())
                    .chain(env::split_paths(&original).filter(|path| !path.as_os_str().is_empty()));
                cmd.args(["-p", "no:cacheprovider", "-p", "broccoli_pytest_results"])
                    .env("PYTHONPATH", env::join_paths(paths)?)
                    .env("BROCCOLI_PYTEST_REPORT", &evidence.file);
            }
            Reporter::Node | Reporter::Workspace => {
                let pattern = if evidence.kind == Reporter::Workspace {
                    "workspace/tests/*.test.mjs"
                } else {
                    "tests/*.test.mjs"
                };
                cmd = Command::new("node");
                cmd.args([
                    "--test",
                    "--test-reporter=spec",
                    "--test-reporter-destination=stdout",
                ])
                .arg(format!("--test-reporter={}", reporter.display()))
                .arg(format!("--test-reporter-destination={file}"))
                .arg(pattern);
            }
            Reporter::Unittest => {}
        }
    }
    cmd.current_dir(root);
    for variable in [
        "BROCCOLI_CHECK_TIMINGS_FILE",
        "BROCCOLI_SCENARIO_ID",
        "BROCCOLI_DOC_FILES",
        "BROCCOLI_QUICK_FILES",
        "BROCCOLI_FAILED_CHECKS",
    ] {
        cmd.env_remove(variable);
    }
    Ok(cmd)
}

fn server_failure(line: &str) -> Option<String> {
    let text = regex!(r"\x1b\[[\d;]*m").replace_all(line, "");
    let text = text.trim_start();
    if !text.starts_with("[WebServer]") {
        return None;
    }
    if regex!(r"(?i-u)\bpanic(?:ked)?\b").is_match(text) {
        return Some("Playwright server panic".to_owned());
    }
    if regex!(r"(?i-u)\b(?:unhandled(?:[ _-]?promise)?[ _-]?(?:error|exception|rejection)|uncaught[ _-]?(?:error|exception)|fatal[ _-]?error)\b").is_match(text) {
        return Some("Playwright server unhandled error".to_owned());
    }
    if regex!(r"(?i-u)\brecover(?:y|ing|ed)\b").is_match(text) {
        let count = regex!(r#"(?i-u)\bfailed["']?\s*[:=]\s*["']?([1-9]\d*)"#).captures(text)?;
        return Some(format!(
            "Playwright server recovery failed count {}",
            count[1].chars().take(12).collect::<String>()
        ));
    }
    None
}

#[derive(Default)]
struct OutputEvidence {
    tail: String,
    failure: Option<String>,
    unittest: u64,
    cargo_count: usize,
    rust_names: Vec<String>,
}

fn capture(
    input: impl Read,
    mut output: impl Write,
    stderr: bool,
    kind: Option<Reporter>,
    evidence: Option<&Evidence>,
    observations: &Mutex<OutputEvidence>,
) -> Result<()> {
    let mut reader = BufReader::new(input);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? != 0 {
        let _ = output.write_all(&line);
        let _ = output.flush();
        let body = String::from_utf8_lossy(&line);
        let mut state = observations
            .lock()
            .map_err(|_| anyhow::anyhow!("Check observation lock failed"))?;
        state.tail.push_str(&body);
        if state.tail.len() > 4096 {
            let offset = state.tail.ceil_char_boundary(state.tail.len() - 4096);
            state.tail.drain(..offset);
        }
        if kind == Some(Reporter::Playwright) && state.failure.is_none() {
            state.failure = server_failure(&body);
        }
        if kind == Some(Reporter::Unittest)
            && stderr
            && let Some(count) = regex!(r"^Ran (\d+) tests? in ").captures(&body)
        {
            state.unittest = count[1].parse().unwrap_or(0);
        }
        if !stderr
            && evidence.is_some_and(|value| {
                matches!(value.kind, Reporter::Cargo | Reporter::CargoRequired)
            })
            && let Some(test) = regex!(r"^test ([\p{L}\p{N}_:]+) \.\.\. ok$")
                .captures(body.trim_end_matches(['\r', '\n']))
        {
            state.cargo_count += 1;
            let module = test[1].rsplit("::").nth(1);
            if evidence.is_some_and(|value| {
                value
                    .ids
                    .iter()
                    .any(|id| module == Some(&id.replace('-', "_")))
            }) {
                state.rust_names.push(test[1].to_owned());
            }
        }
        line.clear();
    }
    Ok(())
}

fn read_results(file: &Path) -> Result<Option<Vec<u8>>> {
    match file.symlink_metadata() {
        Ok(meta) if meta.is_file() && meta.len() <= 16 * 1024 * 1024 => Ok(Some(fs::read(file)?)),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn browser_titles(suites: &Value, titles: &mut Vec<String>) {
    for suite in suites.as_array().into_iter().flatten() {
        for spec in suite["specs"].as_array().into_iter().flatten() {
            if spec["tests"].as_array().is_some_and(|tests| {
                !tests.is_empty()
                    && tests.iter().all(|test| {
                        test["status"] == "expected"
                            && test["expectedStatus"] == "passed"
                            && test["results"].as_array().is_some_and(|results| {
                                results.iter().any(|result| result["status"] == "passed")
                            })
                    })
            }) && let Some(title) = spec["title"].as_str()
            {
                titles.push(title.to_owned());
            }
        }
        browser_titles(&suite["suites"], titles);
    }
}

fn passed_tests(evidence: &Evidence, observations: &OutputEvidence) -> Result<(Vec<String>, bool)> {
    let mut names = Vec::new();
    let native_passes;
    if matches!(evidence.kind, Reporter::Cargo | Reporter::CargoRequired) {
        names.clone_from(&observations.rust_names);
        native_passes = evidence.kind != Reporter::CargoRequired || observations.cargo_count > 0;
    } else {
        let bytes = read_results(&evidence.file)?.unwrap_or_default();
        if evidence.kind == Reporter::Playwright {
            if !bytes.is_empty() {
                let json: Value = serde_json::from_slice(&bytes)?;
                browser_titles(&json["suites"], &mut names);
            }
            native_passes = true;
        } else {
            let rows = bytes
                .split(|byte| *byte == b'\n')
                .filter(|row| !row.is_empty())
                .map(serde_json::from_slice::<Value>)
                .collect::<serde_json::Result<Vec<_>>>()?;
            names.extend(rows.iter().filter_map(Value::as_str).map(str::to_owned));
            native_passes = match evidence.kind {
                Reporter::AdoptedJs => !names.is_empty(),
                Reporter::Pytest => rows
                    .iter()
                    .any(|row| row["passed"].as_u64().is_some_and(|passed| passed > 0)),
                _ => true,
            };
        }
        names.retain(|name| {
            evidence
                .ids
                .iter()
                .any(|id| name.starts_with(&format!("[{id}] ")))
        });
    }
    names.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    names.dedup();
    Ok((names, native_passes))
}

#[derive(Default)]
struct Outcome {
    cpu_ms: Option<u64>,
    passed: bool,
    diagnostic: Option<String>,
    tests: Vec<String>,
}

fn diagnostic(tail: &str) -> Option<String> {
    let accepted = regex!(r"(?i)expected|received|assert|error|failed|✖");
    let private = regex!(r"(?i)password|secret|token|authorization|bearer|api[-_]?key|cookie|://");
    let lines = tail
        .lines()
        .filter(|line| accepted.is_match(line) && !private.is_match(line))
        .collect::<Vec<_>>();
    let text = lines[lines.len().saturating_sub(8)..].join("\n");
    (!text.is_empty()).then(|| text.chars().take(1000).collect())
}

// Local reference budgets (elapsed ms, CPU ms). These are diagnostic only.
// Apply to the Harness inventory, never to a product with a similar gate name.
fn harness_budget(name: &str) -> Option<(u64, u64)> {
    match name {
        "Harness tests" => Some((240_000, 700_000)),
        HARNESS_NATIVE_TESTS => Some((200_000, 400_000)),
        "Workspace tests" => Some((170_000, 120_000)),
        "Workspace build" => Some((25_000, 15_000)),
        "Generated project and browser" => Some((150_000, 450_000)),
        _ => None,
    }
}

pub(crate) fn copy_metrics(source: &Value, target: &mut Value) {
    for key in ["cpuMs", "elapsedBudgetMs", "cpuBudgetMs"] {
        if let Some(ms) = source[key].as_u64().filter(|ms| *ms < 1 << 53) {
            target[key] = json!(ms);
        }
    }
}

pub(crate) fn overruns(row: &Value) -> Vec<String> {
    if row["status"] == "reused" {
        return vec![];
    }
    [
        ("elapsed", "durationMs", "elapsedBudgetMs"),
        ("CPU", "cpuMs", "cpuBudgetMs"),
    ]
    .into_iter()
    .filter_map(|(label, metric, budget)| {
        let actual = row[metric].as_u64()?;
        let limit = row[budget].as_u64()?;
        (actual > limit).then(|| format!("{label} {actual} ms exceeds {limit} ms"))
    })
    .collect()
}

// A process-wide RUSAGE_CHILDREN delta would include siblings from other lanes.
// Reap only the child we own and preserve the raw wait status (including signals).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn wait_measured(
    child: &mut std::process::Child,
) -> io::Result<(std::process::ExitStatus, Option<u64>)> {
    use std::os::unix::process::ExitStatusExt;
    let mut status = 0;
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    loop {
        // SAFETY: both outputs are writable for the duration of the call.
        let pid = unsafe {
            libc::wait4(
                child.id() as libc::pid_t,
                &mut status,
                0,
                usage.as_mut_ptr(),
            )
        };
        if pid > 0 {
            // SAFETY: a successful wait4 initialized the resource usage.
            let usage = unsafe { usage.assume_init() };
            let micros = |time: libc::timeval| time.tv_sec as u64 * 1_000_000 + time.tv_usec as u64;
            let cpu = (micros(usage.ru_utime) + micros(usage.ru_stime)) / 1000;
            return Ok((std::process::ExitStatus::from_raw(status), Some(cpu)));
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn wait_measured(
    child: &mut std::process::Child,
) -> io::Result<(std::process::ExitStatus, Option<u64>)> {
    child.wait().map(|status| (status, None))
}

fn execute(
    step: &Step,
    root: &Path,
    scenario: Option<&str>,
    launched: Option<std::sync::mpsc::Sender<()>>,
) -> Result<Outcome> {
    if let Some(files) = &step.markdown {
        if let Some(launched) = launched {
            let _ = launched.send(());
        }
        return match markdown(root, files) {
            Ok(()) => Ok(Outcome {
                passed: true,
                ..Default::default()
            }),
            Err(error) => {
                eprintln!("{error:#}");
                Ok(Outcome::default())
            }
        };
    }
    let evidence = evidence(step, root, scenario)?;
    let mut cmd = command_for(step, root, evidence.as_ref())?;
    let fixture = module_script(step)
        .map(|_| {
            tempfile::Builder::new()
                .prefix("broccoli-module-")
                .tempdir()
        })
        .transpose()?;
    if let Some(dir) = &fixture {
        cmd.env("BROCCOLI_FIXTURE_DIR", dir.path().canonicalize()?);
    }
    let collect = matches!(
        step.reporter,
        Some(Reporter::Playwright | Reporter::Unittest)
    ) || env::var_os("BROCCOLI_EVIDENCE_DIR").is_some()
        || evidence.as_ref().is_some_and(|evidence| {
            matches!(evidence.kind, Reporter::Cargo | Reporter::CargoRequired)
        });
    let observations = Mutex::new(OutputEvidence::default());
    if collect {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    let child = cmd.spawn();
    if let Some(launched) = launched {
        let _ = launched.send(());
    }
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            eprintln!("{error}");
            return Ok(Outcome::default());
        }
    };
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (status, cpu_ms) = std::thread::scope(|scope| -> Result<_> {
        let out = stdout.map(|stream| {
            scope.spawn(|| {
                capture(
                    stream,
                    io::stdout(),
                    false,
                    step.reporter,
                    evidence.as_ref(),
                    &observations,
                )
            })
        });
        let err = stderr.map(|stream| {
            scope.spawn(|| {
                capture(
                    stream,
                    io::stderr(),
                    true,
                    step.reporter,
                    evidence.as_ref(),
                    &observations,
                )
            })
        });
        let status = wait_measured(&mut child)?;
        for thread in out.into_iter().chain(err) {
            thread
                .join()
                .map_err(|_| anyhow::anyhow!("Check output reader failed"))??;
        }
        Ok(status)
    })?;
    let mut observed = observations
        .into_inner()
        .map_err(|_| anyhow::anyhow!("Check observation lock failed"))?;
    let mut tests = Vec::new();
    if status.success() {
        let native_no_test = step.reporter == Some(Reporter::Unittest) && observed.unittest == 0;
        let evidence_no_test = if let Some(evidence) = &evidence {
            match passed_tests(evidence, &observed) {
                Ok((names, native_passes)) => {
                    tests = names;
                    !native_passes
                }
                Err(error) => {
                    eprintln!("Could not read test results: {error:#}");
                    matches!(
                        evidence.kind,
                        Reporter::Pytest | Reporter::AdoptedJs | Reporter::CargoRequired
                    )
                }
            }
        } else {
            false
        };
        if native_no_test || evidence_no_test {
            observed.failure = Some("Native test command did not report a passing test".to_owned());
        }
    }
    let passed = status.success() && observed.failure.is_none();
    if let Some(failure) = &observed.failure {
        eprintln!("{failure}");
    }
    Ok(Outcome {
        cpu_ms,
        passed,
        diagnostic: observed
            .failure
            .or_else(|| (!passed).then(|| diagnostic(&observed.tail)).flatten()),
        tests: if passed { tests } else { Vec::new() },
    })
}

fn artifact_label(root: &Path) -> Result<&'static str> {
    if env::var("BROCCOLI_EVIDENCE_VERSION").is_ok_and(|version| !version.is_empty()) {
        return Ok("Artifacts");
    }
    let Ok(result) = Command::new("git")
        .args(["show", "HEAD:package.json"])
        .current_dir(root)
        .stderr(Stdio::null())
        .output()
    else {
        return Ok("Artifacts");
    };
    if !result.status.success() {
        return Ok("Artifacts");
    }
    let pkg: Value = serde_json::from_slice(&result.stdout)?;
    if pkg["scripts"]["spec:validate"].is_null() || !pkg["scripts"]["artifacts:validate"].is_null()
    {
        return Ok("Artifacts");
    }
    Ok(
        if pkg["packageManager"]
            .as_str()
            .is_some_and(|manager| manager.starts_with("npm@"))
        {
            "spec:validate"
        } else {
            "OpenSpec"
        },
    )
}

fn record(
    timing: &Mutex<Option<fs::File>>,
    root: &Path,
    step: &Step,
    elapsed: u64,
    outcome: &Outcome,
) -> Result<()> {
    let mut timing = timing
        .lock()
        .map_err(|_| anyhow::anyhow!("Check timing lock failed"))?;
    if timing.is_none() && step.budget.is_none() {
        return Ok(());
    }
    let name = if step.name == "Artifacts" {
        artifact_label(root)?
    } else {
        &step.name
    };
    let mut row = json!({"name": name,"durationMs":elapsed,"status": if outcome.passed {"passed"} else {"failed"}});
    if let Some(cpu) = outcome.cpu_ms {
        row["cpuMs"] = json!(cpu);
    }
    if let Some((wall, cpu)) = step.budget {
        row["elapsedBudgetMs"] = json!(wall);
        row["cpuBudgetMs"] = json!(cpu);
        for warning in overruns(&row) {
            eprintln!("Performance warning: {name} {warning}");
        }
    }
    let Some(timing) = timing.as_mut() else {
        return Ok(());
    };
    if let Some(diagnostic) = &outcome.diagnostic {
        row["diagnostic"] = json!(diagnostic);
    }
    if !outcome.tests.is_empty() {
        row["passedTests"] = json!(outcome.tests);
    }
    let mut body = serde_json::to_vec(&row)?;
    body.push(b'\n');
    timing.write_all(&body)?;
    Ok(())
}

fn run_batch(
    lanes: Batch,
    root: &Path,
    timing: &Mutex<Option<fs::File>>,
    scenario: Option<&str>,
) -> Result<bool> {
    std::thread::scope(|scope| -> Result<bool> {
        let mut tasks = Vec::new();
        for lane in lanes {
            let (send, ready) = std::sync::mpsc::channel();
            tasks.push(scope.spawn(move || -> Result<bool> {
                let mut launched = Some(send);
                for step in lane {
                    let start = Instant::now();
                    let outcome = execute(&step, root, scenario, launched.take())?;
                    let elapsed = (start.elapsed().as_secs_f64() * 1000.0).round() as u64;
                    record(timing, root, &step, elapsed, &outcome)?;
                    if !outcome.passed {
                        return Ok(false);
                    }
                }
                Ok(true)
            }));
            // Preserve dispatch order without waiting for a running suite.
            let _ = ready.recv();
        }
        let mut success = true;
        for task in tasks {
            success &= task
                .join()
                .map_err(|_| anyhow::anyhow!("Check lane failed"))??;
        }
        Ok(success)
    })
}

fn prioritized(batch: Batch, priority: &IndexSet<&str>) -> [Batch; 2] {
    let (retry, rest): (Batch, Batch) = batch.into_iter().partition(|lane| {
        lane.iter()
            .any(|step| priority.contains(step.name.as_str()))
    });
    let (cheap, mut expensive): (Batch, Batch) = retry
        .into_iter()
        .partition(|lane| lane.iter().all(|step| step.cheap));
    expensive.extend(rest);
    [cheap, expensive]
}

pub fn run(args: &[String]) -> Result<u8> {
    ensure!(
        args.len() >= 2 && (args.len() == 2 || !matches!(args[1].as_str(), "check" | "ci")),
        "Usage: check-runner.mjs <harness|product> <check|ci|focused|quick|module|affected> [args...]"
    );
    let root = env::current_dir()?.canonicalize()?;
    let (project, mode, groups) = (args[0].as_str(), args[1].as_str(), &args[2..]);
    if project == "product" {
        crate::workflow::check::checks()?;
    }
    let batches = check_inventory(&root, project, mode, groups)?;
    run_inventory(batches, &root, &IndexSet::new())
}

fn run_inventory(mut batches: Batches, root: &Path, reuse: &IndexSet<String>) -> Result<u8> {
    let timing = env::var_os("BROCCOLI_CHECK_TIMINGS_FILE")
        .filter(|path| !path.is_empty())
        .map(|path| {
            let mut options = OpenOptions::new();
            options.create(true).append(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.open(path)
        })
        .transpose()?;
    let timing = Mutex::new(timing);
    let failed = env::var("BROCCOLI_FAILED_CHECKS").unwrap_or_default();
    let priority = failed.split(',').collect::<IndexSet<_>>();
    let scenario = env::var("BROCCOLI_SCENARIO_ID").ok();
    if !reuse.is_empty() {
        let mut timing = timing
            .lock()
            .map_err(|_| anyhow::anyhow!("Check timing lock failed"))?;
        let report = timing
            .as_mut()
            .context("Focused evidence output unavailable")?;
        for step in batches.iter().flatten().flatten() {
            if reuse.contains(&step.name) && !must_rebuild(step) {
                serde_json::to_writer(&mut *report, &json!({"name":step.name,"status":"reused"}))?;
                report.write_all(b"\n")?;
            }
        }
        for batch in &mut batches {
            for lane in &mut *batch {
                lane.retain(|step| !reuse.contains(&step.name) || must_rebuild(step));
            }
            batch.retain(|lane| !lane.is_empty());
        }
    }
    for batch in batches {
        for group in prioritized(batch, &priority) {
            if !run_batch(group, root, &timing, scenario.as_deref())? {
                return Ok(1);
            }
        }
    }
    Ok(0)
}

fn must_rebuild(step: &Step) -> bool {
    step.file == "npm" || matches!(step.name.as_str(), "Web build" | "API build" | "Playwright")
}

// Called only by the private verification-candidate subprocess. The public
// check-runner command always runs every selected check.
pub(crate) fn focused_candidate() -> Result<u8> {
    let mut bytes = Vec::new();
    io::stdin().lock().take(65_537).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65_536, "Oversized focused check request");
    let request: Value = serde_json::from_slice(&bytes)?;
    let project = request["project"]
        .as_str()
        .filter(|name| ["harness", "product"].contains(name))
        .context("Unknown focused check project")?;
    let groups: Vec<String> = serde_json::from_value(request["groups"].clone())?;
    let requested: Vec<String> = serde_json::from_value(request["reuse"].clone())?;
    let reuse = requested.into_iter().collect::<IndexSet<_>>();
    let root = env::current_dir()?.canonicalize()?;
    let batches = check_inventory(&root, project, "focused", &groups)?;
    ensure!(
        reuse.iter().all(|name| batches
            .iter()
            .flatten()
            .flatten()
            .any(|step| &step.name == name)),
        "Focused retry contains a check outside the selected inventory"
    );
    run_inventory(batches, &root, &reuse)
}

pub(crate) fn required_standard(
    project: &str,
    pkg: &Value,
    profile: Option<&Value>,
    root: &Path,
    changed_docs: &[String],
) -> Result<Vec<String>> {
    let npm = pkg["packageManager"]
        .as_str()
        .is_some_and(|manager| manager.starts_with("npm@"));
    let mut docs = documentation(root)?;
    docs.extend(changed_docs.iter().cloned());
    if let Some(profile) = profile {
        ensure!(
            pkg.get("broccoliChecks").is_none(),
            "Found both .broccoli/checks.json and package.json broccoliChecks"
        );
        let supported = if npm {
            &[
                "check",
                "ci",
                "quick",
                "focused",
                "reporters",
                "requireUnset",
            ][..]
        } else {
            &["check", "ci"][..]
        };
        for field in profile
            .as_object()
            .context("Expected an object for .broccoli/checks.json")?
            .keys()
        {
            ensure!(
                supported.contains(&field.as_str()),
                "Unknown checks.json field {field}"
            );
        }
    }
    if npm && project == "product" {
        let config = profile.unwrap_or(&pkg["broccoliChecks"]);
        if profile.is_some() {
            for name in ["roadmap", "workflow", "plan"] {
                npm_step(pkg, config, name)?;
            }
            if let Some(require_unset) = config.get("requireUnset") {
                ensure!(
                    require_unset
                        .as_array()
                        .is_some_and(|values| values.iter().all(|key| {
                            key.as_str().is_some_and(|key| {
                                regex!(r"^[A-Za-z_][A-Za-z0-9_]*$").is_match(key)
                            })
                        })),
                    "Invalid checks.json requireUnset"
                );
            }
            if let Some(reporters) = config.get("reporters") {
                for (name, mode) in reporters
                    .as_object()
                    .context("Expected an object for reporters")?
                {
                    ensure!(
                        matches!(mode.as_str(), Some("playwright" | "vitest")),
                        "Unknown test reporter for {name}"
                    );
                    npm_step(pkg, config, name)?;
                }
            }
            npm_batches(pkg, config, "check", &[], markdown_step(Vec::new()))?;
            for mode in ["quick", "focused"] {
                if let Some(groups) = config.get(mode) {
                    let groups = groups
                        .as_object()
                        .with_context(|| format!("Expected an object for {mode}"))?;
                    ensure!(!groups.contains_key("docs"), "The docs group is built in");
                    if !groups.is_empty() {
                        npm_batches(
                            pkg,
                            config,
                            mode,
                            &groups.keys().cloned().collect::<Vec<_>>(),
                            markdown_step(Vec::new()),
                        )?;
                    }
                }
            }
        }
        let batches = npm_batches(
            pkg,
            config,
            "ci",
            &[],
            markdown_step(docs.into_iter().collect()),
        )?;
        return Ok(batches
            .into_iter()
            .flatten()
            .flatten()
            .map(|step| step.name)
            .collect());
    }
    let mut names = vec!["Artifacts".to_owned()];
    if !docs.is_empty() {
        names.push("Markdown".to_owned());
    }
    if project == "product" {
        names.extend(
            product_checks()
                .into_iter()
                .chain(rust())
                .flatten()
                .map(|step| step.name),
        );
        names.push(web().name);
        let mut user_steps = [Vec::new(), Vec::new()];
        let mut seen = IndexSet::new();
        if let Some(profile) = profile {
            for (index, mode) in ["check", "ci"].into_iter().enumerate() {
                let Some(scripts) = profile.get(mode) else {
                    continue;
                };
                let scripts = scripts
                    .as_array()
                    .filter(|scripts| !scripts.is_empty())
                    .with_context(|| format!("Expected non-empty pnpm check list for {mode}"))?;
                for script in scripts {
                    let script = script.as_str().unwrap_or_default();
                    let valid = regex!(r"^[a-z][a-z0-9:-]*$").is_match(script)
                        && !["check", "check:ci", "check:project", "check:ci:project"]
                            .contains(&script)
                        && pkg["scripts"][script].as_str().is_some_and(|value| {
                            !value.trim().is_empty()
                                && !value.contains("check-runner.mjs")
                                && !regex!(r"\.agents/cli/run\.sh\s+check-runner(?:\s|$)")
                                    .is_match(value)
                        });
                    ensure!(
                        valid,
                        "Unknown pnpm check script or recursive check {script}"
                    );
                    ensure!(seen.insert(script), "Duplicate pnpm check {script}");
                    user_steps[index].push(format!("Project {script}"));
                }
            }
        }
        let [check_steps, ci_steps] = user_steps;
        names.extend(check_steps);
        names.push("Dashboard build".to_owned());
        names.extend(browser_builds().into_iter().flatten().map(|step| step.name));
        names.push(playwright().name);
        names.extend(ci_steps);
    } else {
        names.push("Harness tests".to_owned());
        names.push(harness_native_tests().name);
        names.extend(workspace(false).into_iter().flatten().map(|step| step.name));
        names.push("Generated project and browser".to_owned());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_workspace_requires_four_disjoint_cargo_commands() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let marker = dir.path().join(".agents/cli/src/workspace/mod.rs");
        fs::create_dir_all(marker.parent().unwrap())?;
        fs::write(marker, "")?;
        let mut checks = check_inventory(dir.path(), "harness", "check", &[])?;
        checks.extend(check_inventory(dir.path(), "harness", "ci", &[])?);
        let suites: Vec<_> = checks
            .iter()
            .flatten()
            .flatten()
            .filter(|s| s.reporter.is_some())
            .collect();
        assert_eq!(suites.len(), 4);
        for (name, args) in [
            ("Rust tests", &["--test", "*"][..]),
            (
                "Harness tests",
                &["--bin", "broccoli", "--", "--skip", "workspace::"],
            ),
            ("Workspace tests", &["--bin", "broccoli", "workspace::"]),
            (
                "Generated project and browser",
                &["--test", "bootstrap", "--", "--ignored", "--nocapture"],
            ),
        ] {
            let suite = suites
                .iter()
                .find(|s| s.name == name)
                .context("Missing Cargo command")?;
            assert_eq!(suite.file, "cargo");
            assert!(suite.reporter == Some(Reporter::CargoRequired));
            assert_eq!(&suite.args[6..], args);
            let proof = evidence(suite, dir.path(), None)?;
            let command = command_for(suite, dir.path(), proof.as_ref())?;
            assert_eq!(command.get_args().filter(|arg| *arg == "--").count(), 1);
        }
        Ok(())
    }

    #[test]
    fn rejects_npm_scripts_that_reenter_the_migrated_runner() {
        let pkg = json!({"scripts": {
            "recursive": "sh .agents/cli/run.sh check-runner product check",
            "safe": "node --test tests"
        }});
        assert!(npm_step(&pkg, &json!({}), "recursive").is_err());
        assert!(npm_step(&pkg, &json!({}), "safe").is_ok());
    }

    #[test]
    fn builds_run_before_browser_and_failed_formatting_gets_a_barrier() -> Result<()> {
        let root = tempfile::tempdir()?;
        let groups = vec!["rust".to_owned(), "browser".to_owned()];
        let batches = check_inventory(root.path(), "product", "focused", &groups)?;
        assert_eq!(batches.len(), 3);
        let names = |batch: &Batch| -> Vec<String> {
            batch
                .iter()
                .flatten()
                .map(|step| step.name.clone())
                .collect()
        };
        assert!(names(&batches[0]).contains(&"Rust format".to_owned()));
        assert!(names(&batches[1]).contains(&"API build".to_owned()));
        assert_eq!(names(&batches[2]), ["Playwright"]);
        let [prioritized, remaining] =
            prioritized(batches[0].clone(), &IndexSet::from(["Rust format"]));
        assert_eq!(names(&prioritized), ["Rust format"]);
        assert!(!names(&remaining).is_empty());
        Ok(())
    }

    #[cfg(harness_checkout)]
    #[test]
    fn permits_only_mapped_links_from_intact_skill_packages() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path().canonicalize()?;
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let package = ".agents/skills/broccoli-accesslint";
        let entry = format!("{package}/SKILL.md");
        let dependency = format!("{package}/references/methodology.md");
        for path in [
            ".agents/skill-sources.yaml",
            &entry,
            &format!("{package}/manifest.json"),
            &format!("{package}/references/checkpoints.md"),
            &dependency,
        ] {
            let dest = root.join(path);
            fs::create_dir_all(dest.parent().context("Fixture parent")?)?;
            fs::copy(source.join(path), dest)?;
        }
        markdown(&root, std::slice::from_ref(&entry))?;
        fs::write(root.join(&dependency), "Wrong methodology")?;
        assert!(markdown(&root, std::slice::from_ref(&entry)).is_err());
        fs::copy(source.join(&dependency), root.join(&dependency))?;
        let body = fs::read_to_string(root.join(&entry))?;
        fs::write(
            root.join(&entry),
            format!("{body}\n[Missing](unknown.md)\n"),
        )?;
        assert!(markdown(&root, std::slice::from_ref(&entry)).is_err());
        Ok(())
    }

    #[test]
    fn preserves_directional_markdown_validation_and_filters_sensitive_failure_lines() -> Result<()>
    {
        let root = tempfile::tempdir()?;
        let dir = root.path().canonicalize()?;
        fs::write(dir.join("README.md"), "[Missing](missing.md)\n")?;
        assert!(
            markdown(&dir, &["README.md".to_owned()])
                .unwrap_err()
                .to_string()
                .contains("missing.md")
        );
        assert!(files_from(Some(r#"["../separate.md"]"#)).is_err());
        assert_eq!(
            server_failure("[WebServer] recovery failed: 2 secret"),
            Some("Playwright server recovery failed count 2".to_owned())
        );
        assert_eq!(server_failure("test name: possible panic"), None);
        assert_eq!(
            diagnostic("failed assertion\ntoken failed\n"),
            Some("failed assertion".into())
        );
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn malformed_scenario_ids_cannot_disable_required_cargo_evidence() -> Result<()> {
        let root = tempfile::tempdir()?;
        let fixture =
            command("Rust tests", "/bin/sh", &["-c", "exit 0"]).report(Reporter::CargoRequired);
        let too_many = ["fixture-task"; 33].join(",");
        for scenario in ["bad id", too_many.as_str()] {
            let result = execute(&fixture, root.path(), Some(scenario), None)?;
            assert!(!result.passed, "{scenario}");
            assert_eq!(
                result.diagnostic.as_deref(),
                Some("Native test command did not report a passing test")
            );
        }
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn harness_native_lane_requires_tests_and_withholds_evidence_on_failure() -> Result<()> {
        let root = tempfile::tempdir()?;
        let expected = "check_runner::fixture_task::reports_a_pass";
        let batches = check_inventory(root.path(), "harness", "check", &[])?;
        let native = batches
            .iter()
            .flatten()
            .flatten()
            .find(|step| step.name == "Rust tests")
            .context("Harness check should schedule native tests")?;
        assert_eq!(native.file, "cargo");
        assert_eq!(
            native.args,
            [
                "test",
                "--locked",
                "--manifest-path",
                ".agents/cli/Cargo.toml",
                "--target-dir",
                "target/broccoli-cli",
            ]
        );
        assert!(native.reporter == Some(Reporter::CargoRequired));

        let evidence = evidence(native, root.path(), Some("fixture-task"))?
            .context("Expected Cargo test evidence")?;
        let observed = Mutex::new(OutputEvidence::default());
        capture(
            format!("test {expected} ... ok\n").as_bytes(),
            io::sink(),
            false,
            native.reporter,
            Some(&evidence),
            &observed,
        )?;
        let (names, passed) = passed_tests(&evidence, &observed.into_inner().unwrap())?;
        assert!(passed);
        assert_eq!(names, [expected]);

        for (script, diagnostic) in [
            ("exit 1", None),
            (
                "exit 0",
                Some("Native test command did not report a passing test"),
            ),
        ] {
            let fixture =
                command(&native.name, "/bin/sh", &["-c", script]).report(native.reporter.unwrap());
            let outcome = execute(&fixture, root.path(), Some("fixture-task"), None)?;
            assert!(!outcome.passed);
            assert!(outcome.tests.is_empty());
            assert_eq!(outcome.diagnostic.as_deref(), diagnostic);
        }
        Ok(())
    }
}

#[cfg(test)]
mod quality_gate_performance {
    use super::*;

    #[test]
    fn attribute_parallel_gate_costs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("checks.jsonl");
        let timing = Mutex::new(Some(fs::File::create(&path)?));
        // Each lane must observe its peer before exiting. Avoid relying on a
        // wall-time ratio that changes with runner load.
        let lane = |name, peer, code, work| {
            let script = format!(
                ": > {name}; for i in 1 2 3 4 5; do if test -f {peer}; then {work}; : > {name}.done; exit {code}; fi; sleep 0.1; done; exit 2"
            );
            vec![command(name, "sh", &["-c", &script])]
        };
        let batch = vec![
            lane(
                "one",
                "two",
                0,
                "i=0; while test $i -lt 20000; do i=$((i+1)); done",
            ),
            lane("two", "one", 1, ":"),
        ];
        assert!(!run_batch(batch, dir.path(), &timing, None)?);
        let rows: Vec<Value> = fs::read_to_string(path)?
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()?;
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert_eq!(
                row["status"],
                if row["name"] == "one" {
                    "passed"
                } else {
                    "failed"
                }
            );
            let name = row["name"].as_str().unwrap();
            assert!(dir.path().join(format!("{name}.done")).exists());
            assert!(row["durationMs"].is_u64());
            if name == "one" && cfg!(any(target_os = "linux", target_os = "macos")) {
                assert!(row["cpuMs"].as_u64().unwrap() > 0);
            }
            assert_eq!(
                row["cpuMs"].is_u64(),
                cfg!(any(target_os = "linux", target_os = "macos"))
            );
        }
        Ok(())
    }

    #[test]
    fn detect_gate_budget_overruns() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let batches = check_inventory(dir.path(), "harness", "check", &[])?;
        let step = batches
            .iter()
            .flatten()
            .flatten()
            .find(|s| s.name == "Harness tests")
            .unwrap();
        let (wall, cpu) = step.budget.unwrap();
        let path = dir.path().join("timing");
        let timing = Mutex::new(Some(fs::File::create(&path)?));
        let outcome = Outcome {
            passed: true,
            cpu_ms: Some(cpu + 1),
            tests: vec!["retained".into()],
            diagnostic: None,
        };
        record(&timing, dir.path(), step, wall + 1, &outcome)?;
        let actual: Value = serde_json::from_slice(&fs::read(path)?)?;
        assert_eq!(actual["passedTests"], json!(["retained"]));
        assert_eq!(actual["status"], "passed");
        assert_eq!(overruns(&actual).len(), 2);
        let mut row = json!({"name":step.name,"status":"passed","durationMs":wall,"cpuMs":cpu,"elapsedBudgetMs":wall,"cpuBudgetMs":cpu});
        assert!(overruns(&row).is_empty());
        row["durationMs"] = json!(wall + 1);
        assert_eq!(
            overruns(&row),
            [format!("elapsed {} ms exceeds {} ms", wall + 1, wall)]
        );
        row["cpuMs"] = json!(cpu + 1);
        assert_eq!(overruns(&row).len(), 2);
        row["status"] = json!("reused");
        assert!(overruns(&row).is_empty());
        Ok(())
    }
}
