use anyhow::{Context, Result, ensure};
use indexmap::IndexSet;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

type Object = Map<String, Value>;

const MODULES: &str = include_str!("../../modules.yaml");
const DESIGN: &str = include_str!("../../design.yaml");
const SPECIAL_FEATURES: [&str; 3] = ["telegram", "mcp_client", "mcp_server"];

fn yaml(text: &str) -> Result<Value> {
    let options = serde_saphyr::options! {
        strict_booleans: true,
        emit_comments: false,
        budget: serde_saphyr::budget! { max_aliases: 0, max_documents: 1 },
    };
    // The source can contain local settings. Report a parse error without
    // printing snippets from the profile.
    serde_saphyr::from_str_with_options(text, options)
        .map_err(|error| anyhow::anyhow!("{}", error.without_snippet()))
}

fn fields<'a>(value: &'a Value, allowed: &[&str], path: &str) -> Result<&'a Object> {
    let object = value
        .as_object()
        .with_context(|| format!("{path} must be an object"))?;
    for key in object.keys() {
        ensure!(
            allowed.contains(&key.as_str()),
            "Unknown field {path}.{key}"
        );
    }
    Ok(object)
}

fn flags(value: &Value, allowed: &[&str], path: &str) -> Result<Object> {
    let object = fields(value, allowed, path)?;
    validate_flags(object, path)?;
    Ok(object.clone())
}

fn validate_flags(object: &Object, path: &str) -> Result<()> {
    for (key, value) in object {
        ensure!(value.is_boolean(), "{path}.{key} requires true or false");
    }
    Ok(())
}

fn value<'a>(object: &'a Object, key: &str, default: &'a Value) -> &'a Value {
    object.get(key).unwrap_or(default)
}

fn design(value: &Value, catalog: &Object) -> Result<()> {
    let mut keys: Vec<_> = catalog.keys().map(String::as_str).collect();
    keys.push("sites");
    let labels = r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?";
    let domain = Regex::new(&format!(r"(?i-u)^(?:{labels}\.)+{labels}$"))?;
    for (key, choice) in fields(value, &keys, "design")? {
        if key == "sites" {
            ensure!(
                choice.as_array().is_some_and(|sites| !sites.is_empty()
                    && sites.iter().all(|site| site
                        .as_str()
                        .is_some_and(|site| site.len() <= 253 && domain.is_match(site)))),
                "design.sites requires bare domains, e.g. [linear.app]"
            );
        } else {
            let available = catalog[key]["options"]
                .as_object()
                .context("Invalid design catalog")?;
            let options = std::iter::once("own")
                .chain(available.keys().map(String::as_str))
                .collect::<Vec<_>>();
            ensure!(
                choice
                    .as_str()
                    .is_some_and(|choice| options.contains(&choice)),
                "design.{key} — choose {}",
                options.join(", ")
            );
        }
    }
    Ok(())
}

fn visit(
    id: &str,
    chain: &mut Vec<String>,
    catalog: &Object,
    requested: &Object,
    ordered: &mut IndexSet<String>,
) -> Result<()> {
    if ordered.contains(id) {
        return Ok(());
    }
    let needs = catalog
        .get(id)
        .and_then(Value::as_array)
        .with_context(|| format!("Catalog error at {id}"))?;
    ensure!(
        !chain.iter().any(|ancestor| ancestor == id),
        "Catalog error at {id}"
    );
    chain.push(id.to_owned());
    ensure!(
        requested.get(id) != Some(&Value::Bool(false)),
        "{} is explicitly disabled",
        chain.join(" → ")
    );
    for dep in needs {
        let dep = dep
            .as_str()
            .with_context(|| format!("Catalog error at {id}"))?;
        visit(dep, chain, catalog, requested, ordered)?;
    }
    chain.pop();
    ordered.insert(id.to_owned());
    Ok(())
}

fn build_plan(config: &Value, catalog: &Value, design_catalog: &Value) -> Result<Value> {
    let config = fields(
        config,
        &[
            "product",
            "platforms",
            "modules",
            "ai",
            "infrastructure",
            "harness",
            "design",
        ],
        "profile",
    )?;
    let catalog_modules = catalog["modules"]
        .as_object()
        .context("Invalid module catalog")?;
    let catalog_ai = catalog["ai"].as_object().context("Invalid AI catalog")?;
    let product_slug = Regex::new(r"^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$")?;
    let product = config.get("product").and_then(Value::as_str)
        .filter(|product| product.len() <= 63 && product_slug.is_match(product))
        .context("product must be a slug of lowercase ASCII letters, digits and hyphens (up to 63 characters)")?;
    let empty = json!({});
    let platforms = flags(
        value(config, "platforms", &json!({"web": true})),
        &["web", "desktop", "android", "ios"],
        "platforms",
    )?;
    ensure!(
        platforms.get("web") == Some(&Value::Bool(true)),
        "Template requires platforms.web=true"
    );
    if let Some(choice) = config.get("design") {
        design(
            choice,
            design_catalog
                .as_object()
                .context("Invalid design catalog")?,
        )?;
    }
    let mut requested = flags(
        value(config, "modules", &empty),
        &catalog_modules
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        "modules",
    )?;
    let harness = flags(
        value(config, "harness", &empty),
        &["icm", "graphify", "architecture_tests"],
        "harness",
    )?;
    for key in ["icm", "architecture_tests", "graphify"] {
        ensure!(
            harness.get(key) != Some(&Value::Bool(false)),
            "Required template setting harness.{key}"
        );
    }
    let infrastructure = fields(
        value(config, "infrastructure", &empty),
        &["profile", "deployment"],
        "infrastructure",
    )?;
    let profile = infrastructure
        .get("profile")
        .map_or(Some("standard"), Value::as_str)
        .filter(|name| ["minimal", "standard", "multi-product", "growth", "workers"].contains(name))
        .context("Unknown infrastructure.profile")?;
    let deployment = infrastructure
        .get("deployment")
        .map_or(Some("docker-compose"), Value::as_str)
        .filter(|name| *name == "docker-compose")
        .context("Supported deployment plan docker-compose")?;
    let ai_settings = ["enabled", "bots", "mcp", "inference", "compute"];
    let ai_keys = ai_settings
        .into_iter()
        .chain(
            catalog_ai
                .keys()
                .map(String::as_str)
                .filter(|key| !SPECIAL_FEATURES.contains(key)),
        )
        .collect::<Vec<_>>();
    let ai = fields(value(config, "ai", &empty), &ai_keys, "ai")?;
    let mut ai_flags = Object::new();
    ai_flags.insert(
        "enabled".to_owned(),
        value(ai, "enabled", &Value::Bool(false)).clone(),
    );
    ai_flags.extend(
        ai.iter()
            .filter(|(key, _)| !ai_settings.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    validate_flags(&ai_flags, "ai")?;
    let enabled = ai_flags.remove("enabled") == Some(Value::Bool(true));
    let mcp = flags(value(ai, "mcp", &empty), &["client", "server"], "ai.mcp")?;
    let bots = ai
        .get("bots")
        .map_or(Some(&[][..]), |bots| bots.as_array().map(Vec::as_slice))
        .filter(|bots| bots.is_empty() || (bots.len() == 1 && bots[0] == "telegram"))
        .context("Supported ai.bots=[telegram] or []")?;
    let inference = ai
        .get("inference")
        .map_or(Some("remote"), Value::as_str)
        .filter(|mode| ["remote", "local", "hybrid"].contains(mode))
        .context("Unknown ai.inference")?;
    let compute = ai
        .get("compute")
        .map_or(Some("local_first"), Value::as_str)
        .filter(|mode| {
            [
                "local_only",
                "local_first",
                "adaptive",
                "server_first",
                "server_only",
            ]
            .contains(mode)
        })
        .context("Unknown ai.compute")?;
    ensure!(
        enabled
            || (bots.is_empty()
                && !ai_flags
                    .values()
                    .chain(mcp.values())
                    .any(|value| value == &Value::Bool(true))
                && !ai.contains_key("compute")
                && !ai.contains_key("inference")),
        "AI requires ai.enabled=true"
    );
    requested.extend(ai_flags);
    requested.insert("telegram".to_owned(), json!(!bots.is_empty()));
    for (feature, key) in [("mcp_client", "client"), ("mcp_server", "server")] {
        if let Some(value) = mcp.get(key) {
            requested.insert(feature.to_owned(), value.clone());
        } else {
            requested.remove(feature);
        }
    }
    let mut dependencies = catalog_modules.clone();
    dependencies.extend(catalog_ai.clone());
    let mut ordered = IndexSet::new();
    for module in dependencies.keys() {
        if requested.get(module) == Some(&Value::Bool(true)) {
            visit(
                module,
                &mut Vec::new(),
                &dependencies,
                &requested,
                &mut ordered,
            )?;
        }
    }
    let modules: Vec<_> = ordered.iter().collect();
    let implied: Vec<_> = ordered
        .iter()
        .filter(|id| requested.get(*id) != Some(&Value::Bool(true)))
        .collect();
    let clients: Vec<_> = platforms
        .iter()
        .filter(|(_, enabled)| *enabled == &Value::Bool(true))
        .map(|(id, _)| id)
        .collect();
    let mut result = json!({"product": product, "profile": profile, "deployment": deployment, "clients": clients, "modules": modules, "implied": implied});
    if enabled {
        result["inference"] = json!(inference);
        result["compute"] = json!(compute);
    }
    if let Some(design) = config.get("design") {
        result["design"] = design.clone();
    }
    result["graphify"] = json!("required");
    Ok(result)
}

fn upgrade_legacy(config: &mut Value) {
    if let Some(harness) = config.get_mut("harness").and_then(Value::as_object_mut)
        && harness.get("openspec") == Some(&Value::Bool(true))
    {
        harness.shift_remove("openspec");
        if harness.get("graphify") == Some(&Value::Bool(false)) {
            harness.shift_remove("graphify");
        }
    }
}

fn package_product_matches(package: &Value, result: &Value) -> bool {
    match &package["product"] {
        Value::Null | Value::Bool(false) => true,
        Value::String(value) => value.is_empty() || package["product"] == result["product"],
        Value::Number(value) => value.as_f64() == Some(0.0),
        _ => false,
    }
}

pub fn plan(config: &Value) -> Result<Value> {
    build_plan(config, &yaml(MODULES)?, &yaml(DESIGN)?)
}

pub fn load(path: &str) -> Result<(Value, Value)> {
    let path = Path::new(path);
    let text =
        fs::read_to_string(path).with_context(|| format!("Cannot read {}", path.display()))?;
    let mut config = yaml(&text)?;
    upgrade_legacy(&mut config);
    let result = plan(&config)?;
    Ok((config, result))
}

pub fn run(args: &[String]) -> Result<()> {
    let (_, result) = load(args.first().context("Expected a profile path")?)?;
    let package: Value = serde_json::from_slice(&fs::read("package.json")?)?;
    ensure!(
        package_product_matches(&package, &result),
        "product does not match package.json"
    );
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_dependencies_and_reports_implied_modules() -> Result<()> {
        let config = yaml(
            "product: readers\nplatforms: { ios: true, web: true }\nai: { enabled: true, agents: true }\n",
        )?;
        let result = build_plan(&config, &yaml(MODULES)?, &yaml(DESIGN)?)?;
        assert_eq!(result["clients"], json!(["ios", "web"]));
        assert_eq!(
            result["modules"],
            json!([
                "audit",
                "budget",
                "providers",
                "auth",
                "users",
                "rbac",
                "tools",
                "agents"
            ])
        );
        assert_eq!(
            result["implied"],
            json!([
                "audit",
                "budget",
                "providers",
                "auth",
                "users",
                "rbac",
                "tools"
            ])
        );
        Ok(())
    }

    #[test]
    fn rejects_ambiguous_yaml_and_disabled_dependencies() -> Result<()> {
        assert!(yaml("product: one\nproduct: two\n").is_err());
        assert!(yaml("product: one\nplatforms: { web: &flag true, ios: *flag }\n").is_err());
        assert!(yaml("product: one\n---\nproduct: two\n").is_err());
        let config = yaml(
            "product: reader\nmodules: { storage: false }\nai: { enabled: true, rag: true }\n",
        )?;
        let error = build_plan(&config, &yaml(MODULES)?, &yaml(DESIGN)?).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("rag → content_ingestion → storage is explicitly disabled")
        );
        Ok(())
    }

    #[test]
    fn requires_graphify_and_leaves_legacy_profile_bytes_unchanged() -> Result<()> {
        let minimal = json!({"product":"my-project","platforms":{"web":true},"infrastructure":{"profile":"minimal","deployment":"docker-compose"}});
        assert_eq!(plan(&minimal)?["graphify"], "required");
        let mut invalid = minimal;
        invalid["harness"] = json!({"graphify": false});
        assert!(
            plan(&invalid)
                .unwrap_err()
                .to_string()
                .contains("harness.graphify")
        );

        let dir = tempfile::tempdir()?;
        let profile = dir.path().join("broccoli.yaml");
        let input = b"product: pilot\nharness:\n  openspec: true\n  graphify: false\n";
        fs::write(&profile, input)?;
        let (config, result) = load(profile.to_str().context("UTF-8 profile path")?)?;
        assert_eq!(config["harness"], json!({}));
        assert_eq!(result["graphify"], "required");
        assert_eq!(fs::read(profile)?, input);
        Ok(())
    }

    #[test]
    fn upgrades_legacy_profile_and_checks_package_product() -> Result<()> {
        let mut config = yaml("product: pilot\nharness: { openspec: true, graphify: false }\n")?;
        upgrade_legacy(&mut config);
        assert_eq!(config["harness"], json!({}));
        let result = build_plan(&config, &yaml(MODULES)?, &yaml(DESIGN)?)?;
        assert_eq!(result["graphify"], "required");
        assert!(package_product_matches(
            &json!({"product": "pilot"}),
            &result
        ));
        assert!(!package_product_matches(
            &json!({"product": "other"}),
            &result
        ));
        Ok(())
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[cfg(harness_checkout)]
    #[test]
    fn checkout_examples_resolve_declared_modules() -> Result<()> {
        let root = crate::generator::root()?;
        let example = |name: &str| load(root.join("examples").join(name).to_str().unwrap());
        assert_eq!(example("minimal.yaml")?.1["modules"], json!([]));
        let pilot = example("reading-list.yaml")?.1;
        assert_eq!(pilot["compute"], "local_first");
        assert!(
            pilot["implied"]
                .as_array()
                .unwrap()
                .contains(&json!("rbac"))
        );
        Ok(())
    }

    #[test]
    fn complete_graph_orders_every_prerequisite_once() -> Result<()> {
        let catalog = yaml(MODULES)?;
        let flags = |key: &str| {
            catalog[key]
                .as_object()
                .unwrap()
                .keys()
                .map(|key| (key.clone(), Value::Bool(true)))
                .collect::<Object>()
        };
        let mut ai = flags("ai");
        for feature in SPECIAL_FEATURES {
            ai.remove(feature);
        }
        ai.extend([
            ("enabled".into(), json!(true)),
            ("bots".into(), json!(["telegram"])),
            ("mcp".into(), json!({"client":true,"server":true})),
        ]);
        let result = plan(&json!({"product":"all","modules":flags("modules"),"ai":ai}))?;
        let modules = result["modules"].as_array().unwrap();
        let graph = ["modules", "ai"]
            .into_iter()
            .flat_map(|key| catalog[key].as_object().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(modules.len(), graph.len());
        let index = |name: &str| {
            modules
                .iter()
                .position(|item| item == name)
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        for (name, needs) in graph {
            let position = index(name);
            for dep in needs.as_array().unwrap() {
                assert!(
                    index(dep.as_str().unwrap()) < position,
                    "{name} requires {dep}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn malformed_profile_options_are_rejected() {
        for input in [
            json!({"ai":{"enabled":false,"agents":true}}),
            json!({"ai":{"enabled":true,"compute":"upload"}}),
            json!({"modules":{"auth":"false"}}),
            json!({"modules":{"billing":true,"auth":false}}),
            json!({"platforms":{"web":false}}),
            json!({"harness":{"icm":false}}),
            json!({"ai":{"enabled":true,"bots":["unknown"]}}),
            json!({"infrastructure":{"profile":"other"}}),
            json!({"module":{}}),
            json!({"product":"../escape"}),
            json!({"product":"foo\nbar"}),
            json!({"product":1}),
            json!({"ai":null}),
        ] {
            let mut config = json!({"product":"demo"});
            config
                .as_object_mut()
                .unwrap()
                .extend(input.as_object().unwrap().clone());
            assert!(plan(&config).is_err(), "{config}");
        }
    }
}
