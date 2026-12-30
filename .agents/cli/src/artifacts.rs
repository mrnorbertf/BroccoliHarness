use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const NAMES: [&str; 3] = ["proposal", "design", "ux"];
const MAX_OUTPUT: u64 = 4 * 1024 * 1024;

#[cfg(unix)]
fn single_link(metadata: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    metadata.nlink() == 1
}

#[cfg(not(unix))]
fn single_link(_: &Metadata) -> bool {
    // The existing Windows adapter supplies the link-count check until the
    // native implementation can inspect file handles on that platform.
    false
}

fn digest(value: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(value))
}

fn identity(id: &str) -> Result<String> {
    ensure!(
        id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Invalid change ID"
    );
    Ok(format!("changes/{id}"))
}

fn stat(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(info) => Ok(Some(info)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Cannot inspect {}", path.display())),
    }
}

fn directory(root: &Path, path: &str, create: bool) -> Result<Option<PathBuf>> {
    let mut current = root.to_owned();
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        current.push(segment);
        if stat(&current)?.is_none() {
            if !create {
                return Ok(None);
            }
            match fs::create_dir(&current) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("Cannot create {}", current.display()));
                }
            }
        }
        ensure!(
            stat(&current)?.is_some_and(|metadata| metadata.is_dir()),
            "Unsafe directory: {path}"
        );
    }
    Ok(Some(current))
}

fn read_utf8(path: &Path) -> Result<String> {
    // Node's UTF-8 decoding replaces malformed sequences.
    Ok(String::from_utf8_lossy(
        &fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?,
    )
    .into_owned())
}

pub(crate) fn document_paths(root: &Path, prefix: &str) -> Result<Vec<String>> {
    let Some(folder) = directory(root, prefix, false)? else {
        return Ok(Vec::new());
    };
    let entries = fs::read_dir(folder)?
        .map(|entry| Ok(entry?.file_name()))
        .collect::<Result<Vec<_>>>()?;
    let allowed = NAMES.map(|name| format!("{name}.md"));
    ensure!(
        !entries.is_empty()
            && entries
                .iter()
                .all(|entry| allowed.iter().any(|name| entry == name.as_str())),
        "Expected only proposal.md, design.md and optional ux.md in {prefix}"
    );
    allowed
        .into_iter()
        .filter(|name| entries.iter().any(|entry| entry == name.as_str()))
        .map(|name| {
            let path = format!("{prefix}/{name}");
            ensure!(
                stat(&root.join(&path))?.is_some_and(|info| {
                    info.is_file() && single_link(&info) && info.len() <= 262_144
                }),
                "Unsafe or oversized document: {path}"
            );
            Ok(path)
        })
        .collect()
}

fn markdown_prose(body: &str) -> String {
    let fences = Regex::new(r"^ {0,3}(`{3,}|~{3,})").expect("valid regex");
    let fence_end = Regex::new(r"^ {0,3}(`{3,}|~{3,})[ \t]*$").expect("valid regex");
    let indent = Regex::new(r"^(?: {4}| *\t)").expect("valid regex");
    let inline_comment = Regex::new(r"<!--.*?-->").expect("valid regex");
    let mut fence: Option<&str> = None;
    let mut comment = false;
    body.split('\n')
        .map(|line| {
            let mut line = line.strip_suffix('\r').unwrap_or(line);
            if let Some(start) = fence {
                if fence_end
                    .captures(line)
                    .is_some_and(|end| end[1].starts_with(start))
                {
                    fence = None;
                }
                return String::new();
            }
            if !comment {
                fence = fences
                    .captures(line)
                    .and_then(|start| start.get(1))
                    .map(|marker| marker.as_str());
                if fence.is_some() || indent.is_match(line) {
                    return String::new();
                }
            }
            if comment {
                let Some((_, remainder)) = line.split_once("-->") else {
                    return String::new();
                };
                line = remainder;
            }
            let line = inline_comment.replace_all(line, "");
            comment = line.contains("<!--");
            line.split_once("<!--")
                .map_or(line.as_ref(), |(prefix, _)| prefix)
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn sort_js(values: &mut [String]) {
    values.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

fn parse_scenarios(prose: &str, id: &str) -> Result<(Vec<String>, Value)> {
    let heading = Regex::new(r"(?i)^ {0,3}#{3,4}[ \t]+Scenario:(.*)$").expect("valid regex");
    let hashes = Regex::new(r"[ \t]+#+[ \t]*$").expect("valid regex");
    let section = Regex::new(r"^ {0,3}#{1,6}[ \t]")?;
    let field = Regex::new(r"^ {0,3}- (Fixture|Evidence):[ \t]+(.+)$")?;
    let mut current = None;
    let mut notes = json!({});
    let mut names = Vec::new();
    for line in prose.lines() {
        if let Some(captures) = heading.captures(line) {
            let trimmed = hashes.replace(&captures[1], "");
            let name = trimmed.trim();
            ensure!(!name.is_empty(), "Missing scenario title in {id}");
            ensure!(
                !names.iter().any(|existing| existing == name),
                "Use distinct scenario titles in {id} — {name}"
            );
            names.push(name.to_owned());
            current = names.last().cloned();
        } else if section.is_match(line) {
            current = None;
        } else if let Some(title) = current.as_deref()
            && let Some(parts) = field.captures(line)
            && !parts[2].trim().is_empty()
        {
            notes[title][parts[1].to_ascii_lowercase()] = json!(parts[2].trim());
        }
    }
    sort_js(&mut names);
    Ok((names, notes))
}

fn scenario_titles(prose: &str, id: &str) -> Result<Vec<String>> {
    Ok(parse_scenarios(prose, id)?.0)
}

fn link_path(prefix: &str, url: &str, file: &str) -> Result<String> {
    ensure!(!Path::new(url).is_absolute(), "Unsafe link in {file}");
    let mut path: Vec<&str> = prefix.split('/').collect();
    let destination = url.split('#').next().unwrap_or_default();
    for part in Path::new(destination).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => ensure!(path.pop().is_some(), "Unsafe link in {file}"),
            Component::Normal(segment) => {
                path.push(segment.to_str().context("Invalid link encoding")?)
            }
            _ => bail!("Unsafe link in {file}"),
        }
    }
    ensure!(
        path.iter().all(|part| !part.starts_with('.') || [".agents", ".broccoli", ".codex"].contains(part)),
        "Unsafe link in {file}"
    );
    Ok(path.join("/"))
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Value>,
    edges: Vec<Value>,
}

impl Graph {
    fn node(&mut self, id: &str, label: &str, file: &str, hash: Option<&str>) {
        let mut node =
            json!({"id": id, "label": label, "file_type": "document", "source_file": file});
        if let Some(hash) = hash {
            node["digest"] = json!(hash);
        }
        self.nodes.push(node);
    }

    fn edge(&mut self, source: &str, target: &str, relation: &str, file: &str) {
        if !self
            .edges
            .iter()
            .any(|edge| edge["source"] == source && edge["target"] == target)
        {
            self.edges.push(json!({"source": source, "target": target, "relation": relation, "source_file": file, "confidence": "EXTRACTED"}));
        }
    }

    fn data(&self) -> String {
        json!({"nodes": self.nodes, "edges": self.edges}).to_string()
    }
}

fn extract(
    root: &Path,
    id: &str,
    proposal_only: bool,
    ui: bool,
) -> Result<(Map<String, Value>, Graph)> {
    let prefix = identity(id)?;
    let paths = document_paths(root, &prefix)?;
    let mut graph = Graph::default();
    graph.node("change", id, &format!("{prefix}/proposal.md"), None);
    let mut hashes = Map::new();
    let code = Regex::new(r"`[^`\n]*`").expect("valid regex");
    let headings = Regex::new(r"(?m)^#.*$").expect("valid regex");
    let heading_prefix = Regex::new(r"(?m)^##\s+").expect("valid regex");
    let any_heading = Regex::new(r"(?m)^#").expect("valid regex");
    let link_text = Regex::new(r"\[[^\]]*\]\([^)]+\)").expect("valid regex");
    let links = Regex::new(r"\[[^\]\n]+\]\(([^)\s]+)\)").expect("valid regex");
    let external = Regex::new(r"(?i)^(?:https?:|mailto:|#)").expect("valid regex");
    for name in NAMES {
        let file = format!("{prefix}/{name}.md");
        let present = paths.contains(&file);
        if name != "proposal" && (proposal_only || (name == "ux" && !ui && !present)) {
            continue;
        }
        ensure!(present, "Missing {file}");
        let body = read_utf8(&root.join(&file))?;
        let prose = markdown_prose(&body);
        let text = code.replace_all(&prose, "code");
        ensure!(
            !body.contains("{{fill}}")
                && !link_text
                    .replace_all(&headings.replace_all(&text, ""), "")
                    .trim()
                    .is_empty(),
            "Complete the document: {file}"
        );
        let hash = digest(&body);
        graph.node(name, &format!("{id} {name}"), &file, Some(&hash));
        hashes.insert(name.to_owned(), json!(hash));
        if name == "proposal" {
            for heading in ["Goal", "Why", "Approach"] {
                let sections: Vec<_> = heading_prefix
                    .split(&text)
                    .skip(1)
                    .map(|section| section.split_once('\n').unwrap_or((section, "")))
                    .filter(|(title, _)| title.trim() == heading)
                    .collect();
                ensure!(
                    sections.len() == 1
                        && !any_heading
                            .split(sections[0].1)
                            .next()
                            .unwrap_or_default()
                            .trim()
                            .is_empty(),
                    "Expected one nonempty ## {heading} in {file}"
                );
            }
            graph.edge("proposal", "change", "defines", &file);
            for title in scenario_titles(&prose, id)? {
                let key = format!("scenario_{}", &digest(&title)[..16]);
                graph.node(&key, &title, &file, None);
                graph.edge(&key, "proposal", "acceptance_for", &file);
            }
        }
        let mut targets = Vec::new();
        for captures in links.captures_iter(&text) {
            let start = captures.get(0).expect("whole match").start();
            let url = &captures[1];
            if start
                .checked_sub(1)
                .is_some_and(|i| matches!(text.as_bytes()[i], b'!' | b'\\'))
                || external.is_match(url)
            {
                continue;
            }
            let path = link_path(&prefix, url, &file)?;
            let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
            ensure!(
                directory(root, parent, false)?.is_some()
                    && stat(&root.join(&path))?
                        .is_some_and(|info| info.is_file() && single_link(&info)),
                "Broken link {url} in {file}"
            );
            if let Some(target) = NAMES
                .into_iter()
                .find(|name| path == format!("{prefix}/{name}.md") && paths.contains(&path))
            {
                targets.push(target);
                if !proposal_only && target != name {
                    graph.edge(name, target, "references", &file);
                }
            } else {
                let key = format!("source_{}", &digest(&path)[..16]);
                if !graph.nodes.iter().any(|node| node["id"] == key) {
                    graph.node(&key, &path, &path, None);
                }
                graph.edge(&key, name, "referenced_by", &file);
            }
        }
        ensure!(
            name == "proposal" || targets.contains(&"proposal"),
            "{file} must link to proposal.md"
        );
        ensure!(
            name != "ux" || targets.contains(&"design"),
            "{file} must link to design.md"
        );
    }
    Ok((hashes, graph))
}

// The isolated builder receives only graph metadata. It does not import
// project code or inspect source documents.
const BUILDER: &str = r#"
import json, sys, tempfile
import networkx as nx
from pathlib import Path
from importlib.metadata import version
from graphify.build import build_from_json
from graphify.export import to_json
data=json.load(sys.stdin)
g=build_from_json(data, directed=True)
if set(g.nodes) != {n["id"] for n in data["nodes"]} or set(g.edges) != {(e["source"], e["target"]) for e in data["edges"]}:
    raise ValueError("Graphify dropped or merged an artifact link")
for source in g.nodes:
    if source == "change": continue
    if not nx.has_path(g, source, "change"):
        raise ValueError("Disconnected artifact: "+source)
with tempfile.TemporaryDirectory() as folder:
    file=Path(folder)/"graph.json"
    to_json(g, {0:list(g.nodes)}, str(file))
    output=json.loads(file.read_text())
    output["graph"]["graphify"]=version("graphifyy")
    print(json.dumps(output))
"#;

fn python() -> Result<PathBuf> {
    if let Some(path) = env::var_os("GRAPHIFY_PYTHON").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(path);
        ensure!(path.is_absolute(), "GRAPHIFY_PYTHON must be absolute");
        return Ok(path);
    }
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if !dir.is_absolute()
            || dir
                .components()
                .any(|component| component.as_os_str() == "node_modules")
        {
            continue;
        }
        let cli = dir.join("graphify");
        if stat(&cli)?.is_some() {
            let cli = cli.canonicalize()?;
            let path = cli.with_file_name("python");
            if stat(&path)?.is_some() {
                return Ok(path);
            }
        }
    }
    bail!("Graphify required. Install uv tool install graphifyy==0.8.25 or set GRAPHIFY_PYTHON");
}

fn run_python(python: &Path, script: &str, input: &str, seconds: u64) -> Result<String> {
    // Anonymous files prevent a stalled pipe from hiding timeout or buffer
    // failures while Graphify reads input and emits diagnostics.
    let mut stdin = tempfile::tempfile()?;
    stdin.write_all(input.as_bytes())?;
    stdin.rewind()?;
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = Command::new(python)
        .args(["-I", "-c", script])
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout.try_clone()?))
        .stderr(Stdio::from(stderr.try_clone()?))
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let outcome = (|| -> Result<_> {
        loop {
            ensure!(
                stdout.metadata()?.len() <= MAX_OUTPUT && stderr.metadata()?.len() <= MAX_OUTPUT,
                "Graphify output exceeded 4 MiB"
            );
            if let Some(status) = child.try_wait()? {
                break Ok(status);
            }
            ensure!(Instant::now() < deadline, "Graphify timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    })();
    let status = match outcome {
        Ok(status) => status,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    if !status.success() {
        let start = stderr.metadata()?.len().saturating_sub(500);
        stderr.seek(io::SeekFrom::Start(start))?;
        let mut detail = Vec::new();
        stderr.take(500).read_to_end(&mut detail)?;
        bail!("{}", String::from_utf8_lossy(&detail));
    }
    stdout.rewind()?;
    let mut result = String::new();
    stdout.take(MAX_OUTPUT + 1).read_to_string(&mut result)?;
    ensure!(
        result.len() as u64 <= MAX_OUTPUT,
        "Graphify output exceeded 4 MiB"
    );
    Ok(result)
}

fn check_builder() -> Result<()> {
    let interpreter = python()?;
    let version = run_python(
        &interpreter,
        "from graphify.build import build_from_json; from graphify.export import to_json; from importlib.metadata import version; print(version('graphifyy'))",
        "",
        15,
    );
    ensure!(
        version.is_ok_and(|output| output.trim() == "0.8.25"),
        "Install graphifyy==0.8.25 and check GRAPHIFY_PYTHON"
    );
    Ok(())
}

// Graphify emits confidence scores as floats. JSON.stringify emits integral
// scores in integer form. Keep the persisted graph bytes compatible.
fn normalize_graph_numbers(value: &mut Value) {
    match value {
        Value::Array(values) => values.iter_mut().for_each(normalize_graph_numbers),
        Value::Object(values) => values.values_mut().for_each(normalize_graph_numbers),
        Value::Number(number) if number.is_f64() => {
            if let Some(integer) = number
                .as_f64()
                .filter(|number| number.fract() == 0.0 && number.abs() <= 9_007_199_254_740_991.0)
            {
                *number = (integer as i64).into();
            }
        }
        _ => {}
    }
}

fn export_graph(root: &Path, id: &str, graph: &Graph, report: bool) -> Result<Value> {
    let data = graph.data();
    let output = run_python(&python()?, BUILDER, &data, 30)
        .context("Graphify failed. Check GRAPHIFY_PYTHON and graphifyy installation.")?;
    let mut exported: Value = serde_json::from_str(&output)?;
    normalize_graph_numbers(&mut exported);
    ensure!(
        exported["graph"]["graphify"] == "0.8.25",
        "Install the supported graphifyy==0.8.25"
    );
    let nodes = exported["nodes"]
        .as_array()
        .context("Invalid Graphify nodes")?;
    let links = exported
        .get("links")
        .unwrap_or(&exported["edges"])
        .as_array()
        .context("Invalid Graphify links")?;
    ensure!(
        exported["directed"] == true
            && nodes.len() == graph.nodes.len()
            && links.len() == graph.edges.len()
            && graph.edges.iter().all(|edge| links
                .iter()
                .any(|link| link["source"] == edge["source"] && link["target"] == edge["target"])),
        "Graphify export does not match artifact links"
    );
    let hash = digest(&data);
    let (folder, file) = if report {
        (
            format!(".work/reports/{id}"),
            format!("graph-{}.json", &hash[..16]),
        )
    } else {
        (
            format!("graphify-out/{}", identity(id)?),
            "graph.json".to_owned(),
        )
    };
    let dir = directory(root, &folder, true)?.context("Cannot create artifact graph directory")?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(tmp.as_file_mut(), &exported)?;
    tmp.write_all(b"\n")?;
    tmp.persist(dir.join(&file))?;
    Ok(
        json!({"path": format!("{folder}/{file}"), "version": "0.8.25", "digest": hash, "nodes": nodes.len(), "links": links.len()}),
    )
}

fn proposal_prose(root: &Path, id: &str) -> Result<String> {
    let path = identity(id)?;
    if directory(root, &path, false)?.is_none() {
        return Ok(String::new());
    }
    let file = root.join(path).join("proposal.md");
    let Some(meta) = stat(&file)? else {
        return Ok(String::new());
    };
    ensure!(
        meta.is_file() && single_link(&meta) && meta.len() <= 262144,
        "Expected a local proposal at {}",
        file.display()
    );
    Ok(markdown_prose(&read_utf8(&file)?))
}

pub(crate) fn scenarios(root: &Path, id: &str) -> Result<Vec<String>> {
    scenario_titles(&proposal_prose(root, id)?, id)
}

pub(crate) fn scenario_notes(root: &Path, id: &str) -> Result<Value> {
    Ok(parse_scenarios(&proposal_prose(root, id)?, id)?.1)
}

pub(crate) fn approve(root: &Path, s: &mut Value) -> Result<Option<Value>> {
    let stage = s["stage"].as_str().context("Missing stage")?;
    if s["route"] == "research"
        || !matches!(
            stage,
            "requirements" | "design" | "implement" | "verify" | "deliver"
        )
    {
        return Ok(None);
    }
    let id = s["change"].as_str().context("Missing task ID")?;
    let ui = s["scope"]
        .as_array()
        .is_some_and(|scopes| scopes.iter().any(|scope| scope == "ui"));
    let required = ui
        || s["size"] == "large"
        || s["adaptive"]["effective"]["size"] == "large"
        || s["adaptive"]["risk"] == "high";
    if !required && s["documents"].is_null() && directory(root, &identity(id)?, false)?.is_none() {
        if stage == "verify" {
            check_builder()?
        }
        return Ok(None);
    }
    let accepted = validate_change(root, id, stage == "requirements", ui)?;
    if stage != "requirements"
        && let Some(hashes) = s["documents"]["hashes"].as_object()
    {
        for (key, hash) in hashes {
            if stage == "design" && (key != "proposal" || s["route"] != "feature") {
                continue;
            }
            ensure!(
                accepted["hashes"][key] == *hash,
                "Changed {key}.md. Return to {} with workflow back",
                if key == "proposal" && s["route"] == "feature" {
                    "requirements"
                } else {
                    "design"
                }
            );
        }
        ensure!(
            stage == "design" || accepted["graph"]["digest"] == s["documents"]["graph"]["digest"],
            "Document set changed. Return to design"
        );
    }
    let graph = accepted["graph"].clone();
    s["documents"] = accepted;
    Ok(Some(graph))
}
fn validate_change(root: &Path, id: &str, proposal_only: bool, ui: bool) -> Result<Value> {
    let (hashes, graph) = extract(root, id, proposal_only, ui)?;
    Ok(json!({"hashes": hashes, "graph": export_graph(root, id, &graph, false)?}))
}

fn init(root: &Path, id: &str, ui: bool) -> Result<String> {
    let folder = identity(id)?;
    ensure!(
        directory(root, &folder, false)?.is_none(),
        "Change already exists: {folder}"
    );
    let parent = directory(root, "changes", true)?.context("Cannot create changes directory")?;
    let dir = parent.join(id);
    fs::create_dir(&dir)?;
    let write = |name: &str, body: &str| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(name))?;
        file.write_all(body.as_bytes())?;
        Ok(())
    };
    write(
        "proposal.md",
        &format!(
            "# {id}\n\n## Goal\n\n{{{{fill}}}}\n\n## Why\n\n{{{{fill}}}}\n\n## Approach\n\n{{{{fill}}}}\n"
        ),
    )?;
    write(
        "design.md",
        "# Technical design\n\n[Proposal](proposal.md)\n\n{{fill}}\n",
    )?;
    if ui {
        write(
            "ux.md",
            "# UX and UI\n\n[Proposal](proposal.md) · [Design](design.md)\n\n{{fill}}\n",
        )?;
    }
    Ok(folder)
}

pub fn run(args: &[String]) -> Result<()> {
    let root = env::current_dir()?;
    let action = args.first().map(String::as_str);
    let id = args.get(1);
    let flag = args.get(2).map(String::as_str);
    ensure!(
        args.len() <= 3 && (flag.is_none() || (action == Some("init") && flag == Some("--ui"))),
        "Unexpected artifact arguments"
    );
    if action == Some("init") {
        println!(
            "{}",
            init(
                &root,
                id.context("Invalid change ID")?,
                flag == Some("--ui")
            )?
        );
        return Ok(());
    }
    ensure!(
        (action == Some("graph") && id.is_some()) || (action == Some("validate") && id.is_none()),
        "Use init ID [--ui], graph ID or validate"
    );
    let changes = if let Some(id) = id {
        vec![id.to_owned()]
    } else if let Some(folder) = directory(&root, "changes", false)? {
        let mut changes = fs::read_dir(folder)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>>>()?;
        sort_js(&mut changes);
        changes
    } else {
        vec![]
    };
    if changes.is_empty() {
        check_builder()?;
    }
    for change in &changes {
        let result = validate_change(&root, change, false, false)?;
        println!("{change} {}", result["graph"]);
    }
    println!("Validated changes: {}", changes.len());
    Ok(())
}

pub(crate) fn evidence(root: &Path, state: &Value, actor: &Value, revision: &str) -> Result<Value> {
    let id = state["change"].as_str().context("Missing task ID")?;
    identity(id)?;
    let source = format!(".work/reports/{id}/report.md");
    let mut graph = if state["documents"].is_null() {
        let mut graph = Graph::default();
        graph.node("change", id, &source, None);
        graph
    } else {
        let ui = state["scope"]
            .as_array()
            .is_some_and(|s| s.iter().any(|v| v == "ui"));
        let (_, graph) = extract(root, id, false, ui)?;
        ensure!(
            state["documents"]["graph"]["digest"] == digest(graph.data()),
            "Changed artifact inputs"
        );
        graph
    };
    graph.node("revision", revision, &source, None);
    graph.edge("revision", "change", "candidate_for", &source);
    if let Some(rows) = actor["scenarios"].as_array() {
        for (i, row) in rows.iter().enumerate() {
            let key = format!("evidence_{i}");
            let target = row["name"]
                .as_str()
                .map(|name| format!("scenario_{}", &digest(name)[..16]))
                .unwrap_or("change".to_owned());
            let observation = format!("observation {}", i + 1);
            graph.node(
                &key,
                &format!(
                    "{} {}",
                    row["status"].as_str().context("Missing status")?,
                    row["test"].as_str().unwrap_or(&observation)
                ),
                &source,
                None,
            );
            graph.edge(&key, &target, "verifies", &source);
            graph.edge(&key, "revision", "observed_on", &source);
        }
    }
    export_graph(Path::new("."), id, &graph, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Result<tempfile::TempDir> {
        let root = tempfile::tempdir()?;
        init(root.path(), "home", true)?;
        fs::write(
            root.path().join("changes/home/proposal.md"),
            "## Goal\nHome\n## Why\nContinuity\n## Approach\nNew route\n### Scenario: Keyboard\nUse Tab.",
        )?;
        fs::write(
            root.path().join("changes/home/design.md"),
            "[Proposal](proposal.md)\nUse the router.",
        )?;
        fs::write(
            root.path().join("changes/home/ux.md"),
            "[Proposal](proposal.md) [Design](design.md)\nKeep focus visible.",
        )?;
        Ok(root)
    }

    #[test]
    #[cfg(unix)]
    fn connects_visual_plan_and_keeps_scenario_titles() -> Result<()> {
        let root = fixture()?;
        let (hashes, graph) = extract(root.path(), "home", false, true)?;
        assert_eq!(hashes.len(), 3);
        assert!(graph.nodes.iter().any(|node| node["label"] == "Keyboard"));
        assert_eq!(
            graph
                .edges
                .iter()
                .filter(|edge| edge["source"] == "ux")
                .map(|edge| edge["target"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["proposal", "design"]
        );
        assert!(
            init(root.path(), "home", false)
                .unwrap_err()
                .to_string()
                .contains("Change already exists")
        );
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn rejects_code_example_links_and_preserves_graph_on_failure() -> Result<()> {
        let root = fixture()?;
        let graph_dir = root.path().join("graphify-out/changes/home");
        fs::create_dir_all(&graph_dir)?;
        let graph_file = graph_dir.join("graph.json");
        fs::write(&graph_file, b"previous")?;
        let ux = root.path().join("changes/home/ux.md");
        fs::write(
            &ux,
            "[Proposal](proposal.md)\n<!-- [Design](design.md) -->\n```md\n[Design](design.md)\n```\nFocus.",
        )?;
        let result = validate_change(root.path(), "home", false, true);
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("must link to design.md")
        );
        assert_eq!(fs::read(&graph_file)?, b"previous");
        fs::write(
            &ux,
            "[Proposal](proposal.md) [Design](design.md) [Missing](absent.md)\nFocus.",
        )?;
        assert!(
            validate_change(root.path(), "home", false, true)
                .unwrap_err()
                .to_string()
                .contains("Broken link")
        );
        assert_eq!(fs::read(&graph_file)?, b"previous");
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn rejects_linked_documents_and_escaping_references() -> Result<()> {
        let root = fixture()?;
        let design = root.path().join("changes/home/design.md");
        fs::write(
            &design,
            "[Proposal](proposal.md) [Escape](../../../outside)\nUse the router.",
        )?;
        assert!(
            validate_change(root.path(), "home", false, true)
                .unwrap_err()
                .to_string()
                .contains("Unsafe link")
        );
        fs::remove_file(&design)?;
        std::os::unix::fs::symlink("proposal.md", &design)?;
        assert!(
            validate_change(root.path(), "home", false, true)
                .unwrap_err()
                .to_string()
                .contains("Unsafe or oversized document")
        );
        fs::remove_file(&design)?;
        fs::hard_link(root.path().join("changes/home/proposal.md"), &design)?;
        assert!(
            validate_change(root.path(), "home", false, true)
                .unwrap_err()
                .to_string()
                .contains("Unsafe or oversized document")
        );
        Ok(())
    }
    #[test]
    fn reads_only_unique_scenario_titles_from_proposals() -> Result<()> {
        let root = tempfile::tempdir()?;
        let active = root.path().join("changes/demo");
        assert!(scenarios(root.path(), "demo")?.is_empty());
        fs::create_dir_all(&active)?;
        let proposal = active.join("proposal.md");
        fs::write(
            active.join("design.md"),
            "### Scenario: Ignore this design example",
        )?;
        fs::write(
            &proposal,
            "<!--\r\n### Scenario: Hidden\r\n~~~\r\n-->\r\n    ### Scenario: Sample\r\n````md\r\n```\r\n### Scenario: Nested\r\n````\r\n~~~md\r\n### Scenario: Other fenced example\r\n~~~\r\n### Scenario: Retry once ###\r\n#### Scenario: Reject blanks",
        )?;
        assert_eq!(
            scenarios(root.path(), "demo")?,
            ["Reject blanks", "Retry once"]
        );
        assert!(scenarios(root.path(), "other")?.is_empty());
        fs::write(&proposal, "### Scenario: Retry\n#### Scenario: Retry")?;
        assert!(
            scenarios(root.path(), "demo")
                .unwrap_err()
                .to_string()
                .contains("distinct")
        );
        fs::write(&proposal, "### Scenario:  ")?;
        assert!(
            scenarios(root.path(), "demo")
                .unwrap_err()
                .to_string()
                .contains("title")
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn proposal_scenarios_require_local_paths() -> Result<()> {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir()?;
        let active = root.path().join("changes/demo");
        fs::create_dir_all(&active)?;
        let outside = root.path().join("example.md");
        fs::write(&outside, "### Scenario: External")?;
        symlink(outside, active.join("proposal.md"))?;
        symlink(active, root.path().join("changes/other"))?;
        for id in ["demo", "other", "../demo"] {
            assert!(scenarios(root.path(), id).is_err(), "{id}");
        }
        Ok(())
    }
}
