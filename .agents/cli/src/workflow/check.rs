use super::*;
use crate::{plan, registry};
use regex::Regex;

fn array(v: &V) -> Result<&[V]> {
    Ok(v.as_array()
        .filter(|a| !a.is_empty())
        .context("Expected non-empty npm check list")?)
}
fn validate(pkg: &V, profile: &V, external: bool) -> Result<()> {
    let npm = pkg["packageManager"]
        .as_str()
        .is_some_and(|s| s.starts_with("npm@"));
    let script = Regex::new("^[a-z][a-z0-9:-]*$")?;
    let check = |key: &str| -> Result<()> {
        ensure!(
            script.is_match(key)
                && !matches!(
                    key,
                    "check" | "check:ci" | "check:project" | "check:ci:project"
                )
                && pkg["scripts"][key]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty()
                        && !s.contains("check-runner.mjs")
                        && !s.contains("run.sh check-runner")),
            "Unknown {} check script or recursive check {key}",
            if npm { "npm" } else { "pnpm" }
        );
        Ok(())
    };
    if external {
        ensure!(
            pkg.get("broccoliChecks").is_none(),
            "Found both .broccoli/checks.json and package.json broccoliChecks"
        );
        for field in profile
            .as_object()
            .context("Expected an object for .broccoli/checks.json")?
            .keys()
        {
            ensure!(
                matches!(field.as_str(), "check" | "ci")
                    || npm
                        && matches!(
                            field.as_str(),
                            "quick" | "focused" | "reporters" | "requireUnset"
                        ),
                "Unknown checks.json field {field}"
            );
        }
    }
    if !npm {
        let mut seen = HashSet::new();
        for mode in ["check", "ci"] {
            if let Some(xs) = profile.get(mode) {
                for v in xs
                    .as_array()
                    .filter(|xs| !xs.is_empty())
                    .with_context(|| format!("Expected non-empty pnpm check list for {mode}"))?
                {
                    let k = v.as_str().context("Expected a script name")?;
                    check(k)?;
                    ensure!(seen.insert(k), "Duplicate pnpm check {k}");
                }
            }
        }
        return Ok(());
    }
    if external {
        for key in ["roadmap", "workflow", "plan"] {
            check(key)?
        }
        let identifier = Regex::new("^[A-Za-z_][A-Za-z0-9_]*$")?;
        if let Some(keys) = profile.get("requireUnset") {
            ensure!(
                keys.as_array().is_some_and(|xs| xs
                    .iter()
                    .all(|x| x.as_str().is_some_and(|s| identifier.is_match(s)))),
                "Invalid checks.json requireUnset"
            )
        }
        if let Some(reporters) = profile.get("reporters") {
            for (name, value) in reporters
                .as_object()
                .context("Expected an object for reporters")?
            {
                check(name)?;
                ensure!(
                    value == "vitest" || value == "playwright",
                    "Unknown test reporter for {name}"
                );
            }
        }
    }
    let step = |name: &str| -> Result<()> {
        check(name)?;
        let reporter = &profile["reporters"][name];
        ensure!(
            reporter.is_null() || reporter == "vitest" || reporter == "playwright",
            "Unknown test reporter for {name}"
        );
        Ok(())
    };
    if pkg["scripts"]["spec:validate"].is_null() || !pkg["scripts"]["artifacts:validate"].is_null()
    {
        step("artifacts:validate")?
    }
    for mode in ["check", "ci"] {
        let mut seen = HashSet::from(["artifacts:validate", "Artifacts", "Roadmap"]);
        for batch in array(&profile[mode])? {
            for lane in array(batch)? {
                for item in array(lane)? {
                    let name = item.as_str().context("Expected a script name")?;
                    ensure!(seen.insert(name), "Duplicate npm check {name}");
                    step(name)?;
                }
            }
        }
    }
    if external {
        for mode in ["quick", "focused"] {
            if let Some(groups) = profile.get(mode) {
                for (group, xs) in groups.as_object().context("Expected check groups")? {
                    ensure!(group != "docs", "The docs group is built in");
                    ensure!(
                        matches!(group.as_str(), "web" | "browser" | "rust"),
                        "Unknown npm check group"
                    );
                    for v in array(xs)? {
                        step(v.as_str().context("Expected a script name")?)?
                    }
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn checks() -> Result<()> {
    let pkg: V = if Path::new("package.json").exists() {
        serde_json::from_str(&fs::read_to_string("package.json")?)?
    } else {
        json!({})
    };
    let dir = Path::new(".broccoli");
    if dir.try_exists()? {
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "Expected a regular .broccoli directory"
        );
        let file = dir.join("checks.json");
        if let Some(info) = match file.symlink_metadata() {
            Ok(m) => Some(m),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        } {
            ensure!(
                info.is_file() && info.len() <= 262144,
                "Expected a regular .broccoli/checks.json file up to 256 KiB"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    info.nlink() == 1,
                    "Expected a regular .broccoli/checks.json file up to 256 KiB"
                )
            }
            return validate(
                &pkg,
                &serde_json::from_str(&fs::read_to_string(file)?)?,
                true,
            );
        }
    }
    if pkg["packageManager"]
        .as_str()
        .is_some_and(|v| v.starts_with("npm@"))
        && matches!(
            pkg["scripts"]["check:project"].as_str(),
            Some(
                "node .agents/scripts/check-runner.mjs product check"
                    | "sh .agents/cli/run.sh check-runner product check"
            )
        )
    {
        validate(
            &pkg,
            pkg.get("broccoliChecks")
                .context("Missing .broccoli/checks.json or legacy package.json broccoliChecks")?,
            false,
        )?
    }
    Ok(())
}
pub(super) fn run() -> Result<()> {
    let root = std::env::current_dir()?;
    let extensions = plan::extension_workflows(&root)?;
    checks()?;
    for (id, stages) in extensions {
        println!("{id} {}", stages.join(" → "))
    }
    println!("ROADMAP.md {}", roadmap::checked_count(&root)?);
    for name in ["feature", "improvement", "bugfix", "research"] {
        println!("{name} {}", route(name)?.join(" → "))
    }
    println!("Stack skills: {}", registry::check_skills(&root, false)?);
    println!("Roles and links: {}", registry::check_roles(&root, false)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_recursive_and_duplicate_scripts() {
        let pkg = json!({"scripts":{"lint":"lint","unsafe":"node check-runner.mjs"}});
        assert!(validate(&pkg, &json!({"ci":["lint"]}), true).is_ok());
        assert!(validate(&pkg, &json!({"ci":["lint"],"check":["lint"]}), true).is_err());
        assert!(validate(&pkg, &json!({"ci":["unsafe"]}), true).is_err());
    }
}
