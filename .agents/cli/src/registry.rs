use crate::plan::registry_stage_owners;
use anyhow::{Context, Result, ensure};
use indexmap::IndexSet;
use regex::Regex;
use serde_json::{Map, Value};
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::{Digest as Sha256Digest, Sha256};
use std::env;
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const READ_ONLY: &[&str] = &[
    "analyst",
    "architect",
    "reviewer",
    "release",
    "explorer",
    "contract",
];
const SCOPES: &[&str] = &[
    "backend",
    "api",
    "async",
    "web",
    "native",
    "vite",
    "ui",
    "e2e",
    "ai",
    "mcp",
    "search",
    "analogs",
    "creative",
    "landing",
    "visualize",
];
macro_rules! regex {
    ($pattern:literal) => {{
        static RE: OnceLock<Regex> = OnceLock::new();
        #[allow(clippy::regex_creation_in_loops)]
        let regex = RE.get_or_init(|| Regex::new($pattern).expect("valid registry regex"));
        regex
    }};
}

pub struct RoleCounts {
    pub roles: usize,
    pub sources: usize,
    pub links: usize,
}

impl fmt::Display for RoleCounts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{{ roles: {}, sources: {}, links: {} }}",
            self.roles, self.sources, self.links
        )
    }
}

fn read_bytes(root: &Path, path: &str) -> Result<Vec<u8>> {
    fs::read(root.join(path)).with_context(|| format!("Cannot read {path}"))
}

fn read(root: &Path, path: &str) -> Result<String> {
    Ok(String::from_utf8_lossy(&read_bytes(root, path)?).into_owned())
}

fn yaml(text: &str) -> Result<Value> {
    let options = serde_saphyr::options! {
        strict_booleans: true,
        emit_comments: false,
        budget: serde_saphyr::budget! { max_aliases: 0, max_documents: 1 },
    };
    serde_saphyr::from_str_with_options(text, options)
        .map_err(|error| anyhow::anyhow!("Invalid YAML: {}", error.without_snippet()))
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn git_blob(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", bytes.len()).as_bytes());
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn role_sources(
    root: &Path,
    roles: &Map<String, Value>,
    sources: &Map<String, Value>,
    originals: bool,
) -> Result<usize> {
    let mut locations = IndexSet::new();
    let mut links = 0;
    for (id, source) in sources {
        let mapped = roles
            .values()
            .filter(|role| role["parents"].get(id).is_some())
            .count();
        ensure!(
            regex!(r"^[a-z0-9-]+$").is_match(id) && mapped != 0,
            "{id}: no role mapping"
        );
        links += mapped;
        let repo = field(source, "repo");
        let path = field(source, "path");
        ensure!(
            regex!(r"^[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+$").is_match(repo)
                && path
                    .split('/')
                    .all(|part| regex!(r"^[A-Za-z0-9_.-]+$").is_match(part)
                        && part != "."
                        && part != "..")
                && (path.ends_with(".md") || path.ends_with(".toml")),
            "{id}: source path"
        );
        ensure!(
            locations.insert(format!("{repo}/{path}")),
            "{id}: duplicate source"
        );
        let sha = regex!(r"^[a-f0-9]{40}$");
        ensure!(
            sha.is_match(field(source, "blob"))
                && sha.is_match(field(source, "commit"))
                && regex!(r"^[a-f0-9]{64}$").is_match(field(source, "sha256")),
            "{id}: incomplete version pin"
        );
        let notice = field(source, "notice");
        ensure!(
            field(source, "license") == "MIT"
                && notice == format!("{}.md", repo.split('/').next().unwrap_or_default())
                && sha256(&read_bytes(root, &format!(".agents/licenses/{notice}"))?)
                    == field(source, "noticeSha256"),
            "{id}: license or notice"
        );
        if originals {
            let bytes = read_bytes(root, &format!("vendor/roles/{id}.orig"))?;
            ensure!(
                sha256(&bytes) == field(source, "sha256")
                    && git_blob(&bytes) == field(source, "blob"),
                "{id}: modified snapshot or Git blob"
            );
        }
    }
    if originals {
        let mut names = fs::read_dir(root.join("vendor/roles"))?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>>>()?;
        names.sort();
        for file in &names {
            if let Some(name) = file.strip_suffix(".orig") {
                ensure!(sources.contains_key(name), "{file}: orphan snapshot");
            }
        }
    }
    Ok(links)
}

pub fn check_roles(root: &Path, originals: bool) -> Result<RoleCounts> {
    let registry = yaml(&read(root, ".agents/role-sources.yaml")?)?;
    ensure!(
        registry["version"] == 1,
        "Unknown version of role-sources.yaml"
    );
    let roles = registry["roles"]
        .as_object()
        .context("Invalid roles in role-sources.yaml")?;
    let sources = registry["sources"]
        .as_object()
        .context("Invalid sources in role-sources.yaml")?;
    for role in ["lead", "implementer", "qa"]
        .into_iter()
        .chain(READ_ONLY.iter().copied())
    {
        ensure!(
            roles.contains_key(role),
            "{role}: no entry in role-sources.yaml"
        );
    }
    let links = role_sources(root, roles, sources, originals)?;
    for (role, entry) in roles {
        ensure!(regex!(r"^[a-z]+$").is_match(role), "Invalid role ID");
        let body = read(
            root,
            &format!("{}/{role}.toml", crate::plan::role_dir(root)),
        )?;
        let config: toml::Table = toml::from_str(&body)?;
        let get = |field| config.get(field).and_then(toml::Value::as_str);
        ensure!(
            get("name").is_some_and(|name| name == format!("broccoli_{role}"))
                && ["description", "developer_instructions"]
                    .iter()
                    .all(|field| get(*field).is_some_and(|text| !text.trim().is_empty())),
            "{role}: incomplete TOML"
        );
        if originals
            || config.contains_key("model")
            || config.contains_key("model_reasoning_effort")
        {
            ensure!(
                get("model").is_some_and(|name| regex!(r"^\S+$").is_match(name))
                    && get("model_reasoning_effort").is_some_and(|effort| [
                        "none",
                        "minimal",
                        "low",
                        "medium",
                        "high",
                        "xhigh",
                        "max",
                        "ultra",
                        "persistent"
                    ]
                    .contains(&effort)),
                "{role}: check model and model_reasoning_effort"
            );
        }
        let valid_sandbox = if READ_ONLY.contains(&role.as_str()) {
            get("sandbox_mode") == Some("read-only")
        } else {
            !config.contains_key("sandbox_mode")
        };
        ensure!(valid_sandbox, "{role}: modified sandbox_mode");
        let parents = entry["parents"]
            .as_object()
            .with_context(|| format!("{role}: parent count"))?;
        let links = body
            .lines()
            .filter(|line| line.starts_with("# parent: "))
            .collect::<Vec<_>>();
        ensure!(
            !links.is_empty() && links.len() == parents.len(),
            "{role}: parent count"
        );
        for (id, adaptation) in parents {
            let valid = sources.get(id).is_some_and(|source| {
                let repo = field(source, "repo");
                let commit = field(source, "commit");
                let path = field(source, "path");
                links.contains(
                    &format!("# parent: {id} https://github.com/{repo}/blob/{commit}/{path}")
                        .as_str(),
                )
            });
            ensure!(
                valid
                    && adaptation
                        .as_str()
                        .is_some_and(|text| !text.trim().is_empty()),
                "{role}: parent link {id}"
            );
        }
    }
    for (stage, role) in registry_stage_owners(root)? {
        ensure!(roles.contains_key(&role), "{stage}: unknown owner");
    }
    Ok(RoleCounts {
        roles: roles.len(),
        sources: sources.len(),
        links,
    })
}

fn skill_path(id: &str) -> String {
    format!(".agents/skills/{id}/SKILL.md")
}

fn skill_metadata(body: &str) -> Result<Value> {
    yaml(body.split("---").nth(1).unwrap_or_default())
}

fn routed(skill: &Value, scope: &str, stages: impl Iterator<Item = impl AsRef<str>>) -> bool {
    array(&skill["scopes"]).iter().any(|tag| tag == scope)
        && stages.into_iter().all(|stage| {
            array(&skill["stages"])
                .iter()
                .any(|name| name == stage.as_ref())
        })
}

fn selected_skills(
    root: &Path,
    registry: &Value,
    skills: &Map<String, Value>,
) -> Result<Option<IndexSet<String>>> {
    let pattern = regex!(r"^broccoli-[a-z0-9-]+$");
    if let Some(selection) = registry.get("selection") {
        let selection = selection.as_array().context(
            "Expected a list of distinct supported names in .agents/skill-sources.yaml.selection",
        )?;
        let mut names = IndexSet::new();
        for item in selection {
            let valid = item
                .as_str()
                .is_some_and(|id| pattern.is_match(id) && names.insert(id.to_owned()));
            ensure!(
                valid,
                "Expected a list of distinct supported names in .agents/skill-sources.yaml.selection"
            );
        }
        ensure!(
            skills.keys().all(|id| names.contains(id)),
            "Skill registry contains entries outside the installed selection"
        );
        Ok(Some(names))
    } else {
        // The harness may include first-party skills alongside adapted ones.
        // Unregistered adaptations would have no source record.
        let mut directories = fs::read_dir(root.join(".agents/skills"))?
            .filter_map(|entry| match entry {
                Ok(entry) => match entry.file_type() {
                    Ok(kind) if !kind.is_dir() => None,
                    Ok(_) => Some(Ok(entry.file_name().to_string_lossy().into_owned())),
                    Err(error) => Some(Err(error.into())),
                },
                Err(error) => Some(Err(error.into())),
            })
            .collect::<Result<Vec<_>>>()?;
        directories.sort();
        for id in directories
            .iter()
            .filter(|id| id.starts_with("broccoli-") && !skills.contains_key(*id))
        {
            let meta = skill_metadata(&read(root, &skill_path(id))?)?;
            ensure!(
                field(&meta["metadata"], "parent").is_empty()
                    && !root
                        .join(format!(".agents/skills/{id}/manifest.json"))
                        .exists(),
                "{id}: missing parent in skill-sources.yaml"
            );
        }
        Ok(None)
    }
}

fn verify_routing(
    skills: &Map<String, Value>,
    selection: Option<&IndexSet<String>>,
    stages: &indexmap::IndexMap<String, String>,
) -> Result<()> {
    let includes = |name: &str| selection.is_none_or(|names| names.contains(name));
    for name in [
        "broccoli-tailwind-design-system",
        "broccoli-better-accessibility",
    ] {
        if includes(name) {
            ensure!(
                skills.get(name).is_some_and(|skill| routed(
                    skill,
                    "ui",
                    stages.keys().filter(|stage| *stage != "deliver")
                )),
                "{name} is required at every working stage of UI"
            );
        }
    }
    let basic: &[&str] = &["design", "implement", "verify"];
    let required: &[(&str, &str, &[&str])] = &[
        ("frontend-design", "ui", basic),
        ("web-design-guidelines", "ui", basic),
        (
            "ui-ux-pro-max",
            "ui",
            &["requirements", "design", "implement"],
        ),
        (
            "bencium-ux-designer",
            "ui",
            &["requirements", "design", "implement", "verify"],
        ),
        ("accesslint", "ui", basic),
        ("visualize", "ui", basic),
        ("react-native-skills", "native", basic),
    ];
    for (id, scope, stages) in required {
        let name = format!("broccoli-{id}");
        if includes(&name) {
            ensure!(
                skills
                    .get(&name)
                    .is_some_and(|skill| routed(skill, scope, stages.iter())),
                "Missing required stage routing for {id}"
            );
        }
    }
    Ok(())
}

pub(crate) fn packaged_skill_link(
    root: &Path,
    file: &str,
    body: &[u8],
    target: &str,
) -> Result<bool> {
    let Some((id, relative)) = file
        .strip_prefix(".agents/skills/")
        .and_then(|path| path.split_once('/'))
    else {
        return Ok(false);
    };
    if !regex!(r"^broccoli-[a-z0-9-]+$").is_match(id) || relative == "BROCCOLI.md" {
        return Ok(false);
    }
    let package = format!(".agents/skills/{id}");
    let manifest_path = format!("{package}/manifest.json");
    if !root.join(&manifest_path).is_file() {
        return Ok(false);
    }
    let registry = yaml(&read(root, ".agents/skill-sources.yaml")?)?;
    let source = &registry["skills"][id];
    let manifest_bytes = read_bytes(root, &manifest_path)?;
    if sha256(&manifest_bytes) != field(source, "package") {
        return Ok(false);
    }
    let manifest: Value = serde_json::from_slice(&manifest_bytes)?;
    if sha256(body) != field(&manifest["files"], relative) {
        return Ok(false);
    }
    let Some(destination) = manifest["links"][relative][target].as_str() else {
        return Ok(false);
    };
    let upstream = format!(
        "https://github.com/{}/blob/{}/",
        field(source, "repo"),
        field(source, "commit")
    );
    if destination.starts_with(&upstream) {
        return Ok(true);
    }
    if !destination
        .split('/')
        .all(|part| !matches!(part, "." | "..") && regex!(r"^[A-Za-z0-9_.-]+$").is_match(part))
    {
        return Ok(false);
    }
    let candidate = root.join(&package).join(destination);
    Ok(candidate.canonicalize().is_ok_and(|path| path == candidate)
        && fs::symlink_metadata(&candidate)?.is_file()
        && sha256(&fs::read(candidate)?) == field(&manifest["files"], destination))
}

fn verify_skill_package(root: &Path, id: &str, source: &Value, body: &str) -> Result<()> {
    let package = format!(".agents/skills/{id}");
    let canonical_root = root.canonicalize()?;
    let file_bytes = |name: &str| -> Result<Vec<u8>> {
        let relative = format!("{package}/{name}");
        let path = root.join(&relative);
        ensure!(
            path.canonicalize().ok().as_ref() == Some(&canonical_root.join(&relative))
                && fs::symlink_metadata(&path)?.is_file(),
            "{id}: missing or unsafe packaged file {name}"
        );
        read_bytes(root, &relative)
    };
    let hash = |value: &str| regex!(r"^[a-f0-9]{64}$").is_match(value);
    let pin = field(source, "package");
    let manifest_bytes = file_bytes("manifest.json")?;
    ensure!(
        hash(pin) && sha256(&manifest_bytes) == pin,
        "{id}: skill package manifest digest"
    );
    let manifest: Value = serde_json::from_slice(&manifest_bytes)?;
    let path = field(source, "path");
    let prefix = if path == "." {
        String::new()
    } else {
        format!("{path}/")
    };
    let url = format!(
        "https://github.com/{}/blob/{}/{prefix}SKILL.md)",
        field(source, "repo"),
        field(source, "commit")
    );
    ensure!(
        String::from_utf8(file_bytes("BROCCOLI.md")?)?.contains(&url),
        "{id}: broken parent link"
    );
    let notice = format!(".agents/licenses/{}", field(source, "notice"));
    ensure!(
        sha256(&read_bytes(root, &notice)?) == field(&manifest, "noticeSha256"),
        "{id}: skill package license notice digest"
    );
    ensure!(
        manifest["version"] == 1,
        "{id}: skill package manifest version"
    );
    let files = manifest["files"]
        .as_object()
        .context("Expected skill package files")?;
    ensure!(
        field(&manifest["files"], "SKILL.md") == field(source, "sha256")
            && files.contains_key("BROCCOLI.md")
            && skill_metadata(body)?["name"] == source["parent"],
        "{id}: upstream entry or integration missing from package"
    );
    for (name, digest) in files {
        let digest = digest.as_str().unwrap_or_default();
        ensure!(
            name.len() < 512
                && name.split('/').all(|part| {
                    !matches!(part, "." | "..") && regex!(r"^[A-Za-z0-9_.-]+$").is_match(part)
                })
                && name != "manifest.json"
                && hash(digest),
            "{id}: invalid packaged file name or digest"
        );
        ensure!(
            sha256(&file_bytes(name)?) == digest,
            "{id}: modified packaged file {name}"
        );
    }
    Ok(())
}

pub fn check_skills(root: &Path, originals: bool) -> Result<usize> {
    let registry = yaml(&read(root, ".agents/skill-sources.yaml")?)?;
    let skills = registry["skills"]
        .as_object()
        .context("Invalid skill-sources.yaml")?;
    ensure!(registry["version"] == 1, "Invalid skill-sources.yaml");
    let selection = selected_skills(root, &registry, skills)?;
    let stages = registry_stage_owners(root)?;
    verify_routing(skills, selection.as_ref(), &stages)?;
    if let Some(selection) = selection {
        for id in selection.iter().filter(|id| !skills.contains_key(*id)) {
            let meta = skill_metadata(&read(root, &skill_path(id))?)?;
            ensure!(
                meta["name"] == id.as_str() && field(&meta["metadata"], "parent").is_empty(),
                "{id}: invalid selected skill or missing parent in skill-sources.yaml"
            );
        }
    }
    for (id, source) in skills {
        let parent = field(source, "parent");
        ensure!(
            regex!(r"^broccoli-[a-z0-9-]+$").is_match(id)
                && regex!(r"^[a-z0-9-]+$").is_match(parent),
            "{id}: skill name"
        );
        let repo = field(source, "repo");
        let path = field(source, "path");
        ensure!(
            regex!(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$").is_match(repo)
                && (path == "."
                    || regex!(r"^(?:\.(?:agents|claude)/)?[A-Za-z0-9_-]+(?:/[A-Za-z0-9_-]+)*$")
                        .is_match(path)),
            "{id}: parent URL"
        );
        let sha = regex!(r"^[a-f0-9]{40}$");
        let commit = field(source, "commit");
        ensure!(
            sha.is_match(commit)
                && sha.is_match(field(source, "tree"))
                && regex!(r"^[a-f0-9]{64}$").is_match(field(source, "sha256")),
            "{id}: incomplete version pin"
        );
        let skill_stages = array(&source["stages"]);
        ensure!(
            !skill_stages.is_empty()
                && skill_stages.iter().all(|stage| stage
                    .as_str()
                    .is_some_and(|stage| stages.contains_key(stage))),
            "{id}: unknown stage"
        );
        let scopes = array(&source["scopes"]);
        ensure!(
            !scopes.is_empty()
                && scopes
                    .iter()
                    .all(|scope| scope.as_str().is_some_and(|tag| SCOPES.contains(&tag))),
            "{id}: unknown scope"
        );
        let body = read(root, &skill_path(id))?;
        let notice = field(source, "notice");
        ensure!(
            regex!(r"^[A-Za-z0-9_-]+\.md$").is_match(notice)
                && !read(root, &format!(".agents/licenses/{notice}"))?
                    .trim()
                    .is_empty(),
            "{id}: license"
        );
        if source.get("package").is_some() {
            verify_skill_package(root, id, source, &body)?;
        } else {
            let meta = skill_metadata(&body)?;
            ensure!(
                meta["name"] == id.as_str() && meta["metadata"]["parent"] == parent,
                "{id}: parent in metadata"
            );
            let file = if path == "." {
                "SKILL.md".to_owned()
            } else {
                format!("{path}/SKILL.md")
            };
            ensure!(
                body.contains(&format!("https://github.com/{repo}/blob/{commit}/{file})")),
                "{id}: parent link"
            );
            ensure!(
                meta["license"] == source["license"]
                    && body.contains(&format!("(../../licenses/{notice})")),
                "{id}: license"
            );
        }
        if originals {
            let bytes = read_bytes(root, &format!("vendor/skills/{id}.md.orig"))?;
            ensure!(
                sha256(&bytes) == field(source, "sha256"),
                "{id}: modified snapshot"
            );
            ensure!(
                skill_metadata(&String::from_utf8_lossy(&bytes))?["name"] == parent,
                "{id}: name in snapshot"
            );
        }
    }
    Ok(skills.len())
}

pub fn roles(args: &[String]) -> Result<()> {
    let originals = args.iter().any(|arg| arg == "--originals");
    println!(
        "Verified roles, sources and links {}",
        check_roles(&env::current_dir()?, originals)?
    );
    Ok(())
}

pub fn skills(args: &[String]) -> Result<()> {
    let originals = args.iter().any(|arg| arg == "--originals");
    println!(
        "Verified parent links: {}",
        check_skills(&env::current_dir()?, originals)?
    );
    Ok(())
}

#[cfg(all(test, harness_checkout))]
mod checkout_tests {
    use super::*;

    #[test]
    fn validates_shipped_role_sources_and_skill_snapshots() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let counts = check_roles(&root, true)?;
        assert_eq!((counts.roles, counts.sources, counts.links), (9, 23, 27));
        let roles = yaml(&read(&root, ".agents/role-sources.yaml")?)?;
        let roles_using_api_reviewer: Vec<_> = roles["roles"]
            .as_object()
            .context("Expected roles")?
            .iter()
            .filter_map(|(role, entry)| entry["parents"].get("api-reviewer").map(|_| role.as_str()))
            .collect();
        assert_eq!(roles_using_api_reviewer, ["reviewer", "contract"]);
        assert_eq!(check_skills(&root, true)?, 23);
        Ok(())
    }

    fn generated_project() -> Result<(tempfile::TempDir, std::path::PathBuf)> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path().join("pilot");
        let out = root.to_str().context("Expected UTF-8 project path")?;
        assert!(crate::generator::native(
            &["pilot".into(), "--out".into(), out.into()],
            false
        )?);
        Ok((fixture, root))
    }

    fn copy_snapshots(root: &Path, category: &str) -> Result<()> {
        let relative = format!("vendor/{category}");
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(&relative);
        let target = root.join(&relative);
        fs::create_dir_all(&target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            fs::copy(entry.path(), target.join(entry.file_name()))?;
        }
        Ok(())
    }

    #[test]
    fn generated_roles_validate_models_permissions_provenance_and_licenses() -> Result<()> {
        let (_fixture, root) = generated_project()?;
        assert!(!root.join("vendor/roles").exists());
        assert_eq!(check_roles(&root, false)?.roles, 9);
        let role = ".codex/agents/contract.toml";
        let body = read(&root, role)?;
        fs::write(
            root.join(role),
            body.replace("read-only", "workspace-write"),
        )?;
        assert!(
            check_roles(&root, false)
                .err()
                .context("accepts writable contract role")?
                .to_string()
                .contains("contract: modified sandbox_mode")
        );
        fs::write(
            root.join(role),
            body.replace("github.com", "invalid.example"),
        )?;
        assert!(
            check_roles(&root, false)
                .err()
                .context("accepts incorrect source")?
                .to_string()
                .contains("contract: parent link api-reviewer")
        );
        fs::write(root.join(role), body)?;
        let registry_file = ".agents/role-sources.yaml";
        let bytes = read(&root, registry_file)?;
        let mut config = yaml(&bytes)?;
        config["roles"]["contract"]["parents"]
            .as_object_mut()
            .context("Expected parents")?
            .remove("api-reviewer");
        fs::write(root.join(registry_file), config.to_string())?;
        assert!(
            check_roles(&root, false)
                .err()
                .context("accepts missing parent")?
                .to_string()
                .contains("contract")
        );
        fs::write(root.join(registry_file), bytes)?;

        let explorer = ".codex/agents/explorer.toml";
        let body = read(&root, explorer)?;
        let inherited = body
            .lines()
            .filter(|line| !line.starts_with("model"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(root.join(explorer), &inherited)?;
        check_roles(&root, false)?;
        for settings in [
            "model = \"gpt-6-luna\"",
            "model_reasoning_effort = \"high\"",
            "model = \"  \"\nmodel_reasoning_effort = \"high\"",
            "model = \"gpt-6-luna\"\nmodel_reasoning_effort = \"hgh\"",
        ] {
            fs::write(root.join(explorer), format!("{settings}\n{inherited}"))?;
            let error = check_roles(&root, false)
                .err()
                .context("accepts malformed model")?
                .to_string();
            assert!(error.contains("explorer: check model"), "{error}");
        }
        fs::write(root.join(explorer), body)?;

        copy_snapshots(&root, "roles")?;
        fs::write(root.join("vendor/roles/api-reviewer.orig"), "changed")?;
        let error = check_roles(&root, true)
            .err()
            .context("accepts altered original role")?
            .to_string();
        assert!(error.contains("api-reviewer"), "{error}");
        fs::write(root.join(".agents/licenses/EveryInc.md"), "changed")?;
        let error = check_roles(&root, false)
            .err()
            .context("accepts altered role license")?
            .to_string();
        assert!(error.contains("license"), "{error}");
        Ok(())
    }

    #[test]
    fn generated_skills_reject_broken_or_missing_parents_and_corrupt_originals() -> Result<()> {
        let (_fixture, root) = generated_project()?;
        let skill = ".agents/skills/broccoli-rust-patterns/SKILL.md";
        let body = read(&root, skill)?;
        fs::write(
            root.join(skill),
            format!("{body}\nChanged upstream guidance\n"),
        )?;
        assert!(
            check_skills(&root, false)
                .unwrap_err()
                .to_string()
                .contains("broccoli-rust-patterns: modified packaged file SKILL.md")
        );
        fs::write(root.join(skill), body)?;
        let registry_file = ".agents/skill-sources.yaml";
        let bytes = read(&root, registry_file)?;
        let mut config = yaml(&bytes)?;
        config["skills"]
            .as_object_mut()
            .context("Expected skills")?
            .remove("broccoli-rust-patterns");
        fs::write(root.join(registry_file), config.to_string())?;
        let error = check_skills(&root, false).unwrap_err().to_string();
        assert!(
            error.contains("broccoli-rust-patterns") && error.contains("skill-sources.yaml"),
            "{error}"
        );
        fs::write(root.join(registry_file), bytes)?;
        copy_snapshots(&root, "skills")?;
        fs::write(
            root.join("vendor/skills/broccoli-rust-testing.md.orig"),
            "corrupt",
        )?;
        assert!(
            check_skills(&root, true)
                .unwrap_err()
                .to_string()
                .contains("broccoli-rust-testing")
        );
        assert_eq!(check_skills(&root, false)?, 23);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn verifies_git_blob_checksum_format() {
        assert_eq!(
            git_blob(b"hello\n"),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn requires_selected_skills_to_cover_design_stages() -> Result<()> {
        let mut skills = Map::new();
        skills.insert(
            "broccoli-accesslint".to_owned(),
            json!({"scopes":["ui"], "stages":["design","implement"]}),
        );
        let selection = IndexSet::from(["broccoli-accesslint".to_owned()]);
        let stages = indexmap::IndexMap::new();
        assert!(
            verify_routing(&skills, Some(&selection), &stages)
                .unwrap_err()
                .to_string()
                .contains("Missing required stage routing for accesslint")
        );
        skills["broccoli-accesslint"]["stages"] = json!(["design", "implement", "verify"]);
        verify_routing(&skills, Some(&selection), &stages)?;
        Ok(())
    }
}

fn write_github_authorization(
    mut options: impl std::io::Write,
    token: &std::ffi::OsStr,
) -> Result<()> {
    let token = token.to_str().context("Invalid GH_TOKEN")?;
    ensure!(
        token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte)),
        "Invalid GH_TOKEN"
    );
    writeln!(options, "header = \"Authorization: Bearer {token}\"")?;
    Ok(())
}

#[cfg(test)]
mod release_0_9_3 {
    use super::write_github_authorization;
    use std::ffi::OsStr;

    #[test]
    fn accept_dotted_tokens() -> anyhow::Result<()> {
        for token in ["ghs_123_fixture.header.signature", "ghp_legacy-fixture"] {
            let mut config = Vec::new();
            write_github_authorization(&mut config, OsStr::new(token))?;
            assert_eq!(
                config,
                format!("header = \"Authorization: Bearer {token}\"\n").as_bytes()
            );
        }

        for token in [
            "fixture\nline",
            "fixture\rline",
            "fixture\"quote",
            "fixture\\slash",
            "fixture space",
        ] {
            let mut config = Vec::new();
            let error = write_github_authorization(&mut config, OsStr::new(token)).unwrap_err();
            assert_eq!(error.to_string(), "Invalid GH_TOKEN");
            assert!(config.is_empty());
        }
        Ok(())
    }
}

fn github(path: &str) -> Result<Value> {
    use std::io::{Seek, Write};
    use std::process::{Command, Stdio};

    ensure!(
        regex!(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/(?:commits/HEAD|git/trees/[a-f0-9]{40})$")
            .is_match(path)
            && path
                .split('/')
                .all(|segment| segment != "." && segment != ".."),
        "Invalid GitHub API path"
    );
    let mut options = tempfile::tempfile()?;
    options.write_all(b"header = \"Accept: application/vnd.github+json\"\n")?;
    if let Some(token) = env::var_os("GH_TOKEN").filter(|token| !token.is_empty()) {
        write_github_authorization(&mut options, &token)?;
    }
    options.rewind()?;
    let result = Command::new("curl")
        .args([
            "--disable",
            "--config",
            "-",
            "--proto",
            "=https",
            "--no-location",
            "--max-time",
            "20",
            "--max-filesize",
            "67108864",
            "--silent",
            "--write-out",
            "\n%{http_code}",
            "--url",
            &format!("https://api.github.com/repos/{path}"),
        ])
        .env_remove("GH_TOKEN")
        .stdin(Stdio::from(options))
        .stderr(Stdio::null())
        .output()
        .context("Cannot start curl for GitHub updates")?;
    ensure!(result.status.success(), "GitHub request failed — {path}");
    let response = std::str::from_utf8(&result.stdout)?;
    let (body, status) = response
        .rsplit_once('\n')
        .context("Missing GitHub response status")?;
    ensure!(
        status
            .parse::<u16>()
            .is_ok_and(|code| (200..300).contains(&code)),
        "GitHub HTTP {status} — {path}"
    );
    Ok(serde_json::from_str(body)?)
}

type UpdateCache = std::collections::HashMap<String, std::result::Result<Value, String>>;

fn request_cached<'a>(
    request: &mut impl FnMut(&str) -> Result<Value>,
    cache: &'a mut UpdateCache,
    path: String,
) -> Result<&'a Value> {
    cache
        .entry(path.clone())
        .or_insert_with(|| request(&path).map_err(|error| format!("{error:#}")))
        .as_ref()
        .map_err(|error| anyhow::anyhow!("{error}"))
}

fn github_tree<'a>(
    request: &mut impl FnMut(&str) -> Result<Value>,
    cache: &'a mut UpdateCache,
    repo: &str,
    sha: &str,
) -> Result<&'a [Value]> {
    ensure!(
        regex!(r"^[a-f0-9]{40}$").is_match(sha),
        "GitHub did not return a SHA"
    );
    let result = request_cached(request, cache, format!("{repo}/git/trees/{sha}"))?;
    ensure!(result["truncated"] != true, "Incomplete tree from GitHub");
    result["tree"]
        .as_array()
        .map(Vec::as_slice)
        .context("Incomplete tree from GitHub")
}

fn licenses(tree: &[Value]) -> Vec<String> {
    let mut files = tree
        .iter()
        .filter(|item| {
            regex!(r"(?i-u)^(LICENSE|NOTICE|COPYING)([.-]|$)").is_match(field(item, "path"))
        })
        .map(|item| format!("{}={}", field(item, "path"), field(item, "sha")))
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn check_update(
    request: &mut impl FnMut(&str) -> Result<Value>,
    cache: &mut UpdateCache,
    source: &Value,
    kind: &str,
    row: &mut Value,
) -> Result<()> {
    let repo = field(source, "repo");
    let pin = field(source, "commit");
    let commit = request_cached(request, cache, format!("{repo}/commits/HEAD"))?;
    let head = field(commit, "sha").to_owned();
    let root_tree_id = field(&commit["commit"]["tree"], "sha").to_owned();
    if let Some(head) = commit.get("sha") {
        row["head"] = head.clone();
    }
    let root = github_tree(request, cache, repo, &head)?;
    let root_has_skill = root
        .iter()
        .any(|entry| entry["path"] == "SKILL.md" && entry["type"] == "blob");
    let current_licenses = licenses(root);
    let changed_license = current_licenses != licenses(github_tree(request, cache, repo, pin)?);
    row["licenseChanged"] = serde_json::json!(changed_license);
    let path = field(source, "path");
    let mut current = Some(head);
    if path == "." {
        ensure!(
            regex!(r"^[a-f0-9]{40}$").is_match(&root_tree_id),
            "GitHub did not return a SHA of the root tree"
        );
        current = root_has_skill.then_some(root_tree_id);
    } else {
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let Some(base) = current else { break };
            let expected = if parts.peek().is_some() { "tree" } else { kind };
            let tree = github_tree(request, cache, repo, &base)?;
            current = tree
                .iter()
                .find(|entry| entry["path"] == part && entry["type"] == expected)
                .map(|entry| field(entry, "sha").to_owned());
            ensure!(
                current
                    .as_ref()
                    .is_none_or(|sha| regex!(r"^[a-f0-9]{40}$").is_match(sha)),
                "Invalid SHA in tree from GitHub"
            );
        }
    }
    row[kind] = serde_json::json!(current);
    let status = match current {
        None => "missing",
        Some(sha) if source[kind] != sha || changed_license => "changed",
        Some(_) => "current",
    };
    row["status"] = serde_json::json!(status);
    Ok(())
}

fn update_rows(
    registry: &Value,
    roles: bool,
    mut request: impl FnMut(&str) -> Result<Value>,
) -> Result<Vec<Value>> {
    let entries = registry[if roles { "sources" } else { "skills" }]
        .as_object()
        .context("Invalid sources registry")?;
    let kind = if roles { "blob" } else { "tree" };
    let mut report = Vec::new();
    let mut cache = UpdateCache::new();
    for (id, source) in entries {
        let mut row = serde_json::json!({"id": id, "repo": source["repo"], "path": source["path"], "pin": source["commit"]});
        if roles {
            let mapped = registry["roles"]
                .as_object()
                .context("Invalid roles registry")?
                .iter()
                .filter(|(_, role)| role["parents"].get(id).is_some())
                .map(|(role, _)| role)
                .collect::<Vec<_>>();
            row["roles"] = serde_json::json!(mapped);
        }
        if let Err(error) = check_update(&mut request, &mut cache, source, kind, &mut row) {
            row["status"] = serde_json::json!("error");
            row["message"] = serde_json::json!(format!("{error:#}"));
        }
        report.push(row);
    }
    Ok(report)
}

fn update_status(report: &[Value]) -> u8 {
    if report.iter().any(|row| row["status"] == "error") {
        1
    } else if report.iter().any(|row| row["status"] != "current") {
        2
    } else {
        0
    }
}

pub fn updates(roles: bool, args: &[String]) -> Result<u8> {
    let root = env::current_dir()?;
    let path = if roles {
        check_roles(&root, false)?;
        ".agents/role-sources.yaml"
    } else {
        check_skills(&root, false)?;
        ".agents/skill-sources.yaml"
    };
    let report = update_rows(&yaml(&read(&root, path)?)?, roles, github)?;
    if args.iter().any(|arg| arg == "--json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        for row in &report {
            let id = field(row, "id");
            let label = if roles {
                let names = array(&row["roles"])
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>();
                format!("{} ({id})", names.join(", "))
            } else {
                id.to_owned()
            };
            let repo = field(row, "repo");
            let path = field(row, "path");
            let status = field(row, "status");
            let head = field(row, "head");
            let reference = row["message"].as_str().unwrap_or(head);
            println!("{status} {label} ← {repo} {path} {reference}");
            if row["licenseChanged"] == true {
                println!("  License terms or files changed. Review the diff.");
            }
            if status == "changed" || status == "missing" {
                println!(
                    "  https://github.com/{repo}/compare/{}...{head}",
                    field(row, "pin")
                );
                let (kind, key) = if roles {
                    ("file", "blob")
                } else {
                    ("directory", "tree")
                };
                let hash = row[key].as_str().unwrap_or("path not found");
                println!("  SHA of {kind}: {hash}");
            }
        }
    }
    Ok(update_status(&report))
}

#[cfg(test)]
mod update_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn role_updates_distinguish_changed_and_missing_and_share_requests() -> Result<()> {
        let pin = "a".repeat(40);
        let head = "b".repeat(40);
        let directory = "c".repeat(40);
        let blob = "d".repeat(40);
        let incoming = "e".repeat(40);
        let registry = json!({
            "roles": {
                "reviewer": {"parents":{"shared":"one"}},
                "contract": {"parents":{"shared":"one"}}
            },
            "sources": {
                "shared": {"repo":"team/example", "path":"agents/role.md", "commit":pin, "blob":blob},
                "stable": {"repo":"team/example", "path":"agents/stable.md", "commit":pin, "blob":blob},
                "removed": {"repo":"team/example", "path":"agents/old.md", "commit":pin, "blob":blob}
            }
        });
        let mut calls = 0;
        let report = update_rows(&registry, true, |path| {
            calls += 1;
            if path.ends_with("/commits/HEAD") {
                Ok(json!({"sha":head}))
            } else if path.ends_with(&directory) {
                Ok(json!({"tree":[
                    {"path":"role.md","type":"blob","sha":incoming},
                    {"path":"stable.md","type":"blob","sha":blob}
                ]}))
            } else {
                Ok(json!({"tree":[
                    {"path":"agents","type":"tree","sha":directory},
                    {"path":"LICENSE","type":"blob","sha":pin}
                ]}))
            }
        })?;
        assert_eq!(calls, 4);
        assert_eq!(report[0]["roles"], json!(["reviewer", "contract"]));
        assert_eq!(report[0]["status"], "changed");
        assert_eq!(report[0]["blob"], incoming);
        assert_eq!(report[1]["status"], "current");
        assert_eq!(report[2]["status"], "missing");
        assert_eq!(update_status(&report), 2);
        Ok(())
    }

    #[test]
    fn reports_root_skill_license_changes_and_rejects_incomplete_trees() -> Result<()> {
        let pin = "a".repeat(40);
        let head = "b".repeat(40);
        let directory = "c".repeat(40);
        let registry = json!({"skills": {"root":{"repo":"team/repo", "path":".", "commit":pin, "tree":directory}}});
        let report = update_rows(&registry, false, |path| {
            if path.ends_with("/commits/HEAD") {
                Ok(json!({"sha":head,"commit":{"tree":{"sha":directory}}}))
            } else {
                let license = if path.ends_with(&head) { &head } else { &pin };
                Ok(
                    json!({"tree":[{"path":"LICENSE.md","sha":license},{"path":"SKILL.md","type":"blob","sha":pin}]}),
                )
            }
        })?;
        assert_eq!(report[0]["tree"], directory);
        assert_eq!(report[0]["licenseChanged"], true);
        assert_eq!(update_status(&report), 2);
        let report = update_rows(&registry, false, |path| {
            if path.ends_with("/commits/HEAD") {
                Ok(json!({"sha":head}))
            } else {
                Ok(json!({"truncated":true,"tree":[]}))
            }
        })?;
        assert_eq!(report[0]["status"], "error");
        assert_eq!(report[0]["message"], "Incomplete tree from GitHub");
        assert_eq!(update_status(&report), 1);
        Ok(())
    }
}
