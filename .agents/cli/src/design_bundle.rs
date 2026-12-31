//! Owner references are inert input. Never load CSS, follow links or evaluate Markdown.
use crate::upgrade::local;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

pub(crate) fn sources(dir: &str) -> Result<BTreeMap<String, String>> {
    let root = Path::new(dir);
    ensure!(
        !dir.is_empty() && root.symlink_metadata()?.is_dir(),
        "Expected a local design directory"
    );
    let mut files = BTreeMap::new();
    for name in [
        "DESIGN.md",
        "tokens.json",
        "theme.css",
        "variables.css",
        "owner.md",
        "motion.md",
        "roles.json",
    ] {
        let optional = matches!(name, "owner.md" | "motion.md" | "roles.json");
        let src = root.join(name);
        if optional && !src.try_exists()? {
            continue;
        }
        let meta = src
            .symlink_metadata()
            .with_context(|| format!("Missing design source {name}"))?;
        ensure!(
            meta.is_file() && meta.len() <= 2_000_000,
            "Unsafe or oversized design source {name}"
        );
        let body = String::from_utf8(local(root, name)?.context("Missing design source")?)?;
        ensure!(
            !body.trim().is_empty() && !body.contains('\0'),
            "Empty or binary design source {name}"
        );
        files.insert(format!("design-system/sources/{name}"), body);
    }
    let tokens: Value = serde_json::from_str(&files["design-system/sources/tokens.json"])?;
    ensure!(
        tokens.as_object().is_some_and(|o| !o.is_empty()),
        "Expected a nonempty design token object"
    );
    if let Some(raw) = files.get("design-system/sources/roles.json") {
        let roles: BTreeMap<String, String> = serde_json::from_str(raw)?;
        ensure!(!roles.is_empty(), "Expected semantic role mappings");
        let mut css = String::from(":root {\n");
        for (role, key) in roles {
            ensure!(
                matches!(
                    role.as_str(),
                    "primary"
                        | "primary-foreground"
                        | "background"
                        | "foreground"
                        | "ring"
                        | "card"
                        | "border"
                        | "accent"
                ),
                "Unknown design role {role}"
            );
            let color = tokens["color"][&key]["$value"]
                .as_str()
                .context("Missing mapped color")?;
            ensure!(
                color.len() == 7
                    && color.starts_with('#')
                    && color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
                "Expected six-digit mapped color"
            );
            css.push_str(&format!("  --{role}: {color};\n"));
        }
        css.push_str("}\n");
        files.insert("design-system/roles.css".into(), css);
    }
    Ok(files)
}
