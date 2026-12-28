use super::{Path, Plan, Value, fs, git, has_scope, json, regular};
use anyhow::{Context, Result, ensure};
use indexmap::IndexSet;

const PROFILE: &str = ".broccoli/application.json";
pub(super) const PROOF: &str = "application-proof.v1.json";
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

fn note(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| {
        text.trim().encode_utf16().count() >= 3
            && text.encode_utf16().count() <= 300
            && !text.contains(['\r', '\n'])
    })
}

fn identifier(name: &str) -> bool {
    regex!(r"^[a-z][a-z0-9-]{0,62}$").is_match(name)
}

fn local(root: &Path, path: &str) -> Result<Option<String>> {
    let mut file = root.to_owned();
    let mut components = path.split('/').peekable();
    while let Some(component) = components.next() {
        file.push(component);
        let Some(meta) = regular(&file)? else {
            return Ok(None);
        };
        let valid = if components.peek().is_some() {
            meta.is_dir()
        } else {
            #[cfg(unix)]
            let links = {
                use std::os::unix::fs::MetadataExt;
                meta.nlink()
            };
            #[cfg(not(unix))]
            let links = 0;
            meta.is_file() && links == 1 && meta.len() <= 262_144
        };
        ensure!(valid, "Missing application proof or unsafe file {path}");
    }
    let bytes = fs::read(&file)?;
    ensure!(
        bytes.len() <= 262_144,
        "Missing application proof or unsafe file {path}"
    );
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

fn baseline(cwd: &Path, state: &Value, path: &str) -> Result<Option<String>> {
    let Some(base) = state["verificationBase"]
        .as_str()
        .filter(|base| regex!(r"^[a-f0-9]{40}(?:[a-f0-9]{24})?$").is_match(base))
    else {
        return Ok(None);
    };
    let output = git(cwd, &["show", &format!("{base}:{path}")])?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}

fn proposal(cwd: &Path, state: &Value) -> Result<Vec<String>> {
    let id = state["change"]
        .as_str()
        .filter(|id| identifier(id))
        .context("Invalid task ID")?;
    let Some(body) = local(cwd, &format!("changes/{id}/proposal.md"))? else {
        return Ok(Vec::new());
    };
    let mut fence: Option<&str> = None;
    let mut comment = false;
    let mut integrations = Vec::new();
    for mut line in body.lines() {
        if let Some(open) = fence {
            if regex!(r"^ {0,3}(`{3,}|~{3,})[ \t]*$")
                .captures(line)
                .is_some_and(|end| end[1].starts_with(open))
            {
                fence = None;
            }
            continue;
        }
        if !comment {
            fence = regex!(r"^ {0,3}(`{3,}|~{3,})")
                .captures(line)
                .and_then(|open| open.get(1))
                .map(|marker| marker.as_str());
            if fence.is_some() || regex!(r"^(?: {4}| *\t)").is_match(line) {
                continue;
            }
        }
        if comment {
            let Some((_, visible)) = line.split_once("-->") else {
                continue;
            };
            line = visible;
        }
        let visible = regex!(r"<!--.*?-->").replace_all(line, "");
        comment = visible.contains("<!--");
        let visible = visible
            .split_once("<!--")
            .map_or(visible.as_ref(), |(known, _)| known);
        if let Some(found) =
            regex!(r"(?i)^\s*(?:- )?Required real integration:(.*)$").captures(visible)
        {
            integrations.push(found[1].trim().to_owned());
        }
    }
    Ok(integrations)
}

pub(super) fn required(
    cwd: &Path,
    state: &Value,
    plan: &Plan,
    baseline_pkg: &Value,
    package: &Value,
) -> Result<bool> {
    if !proposal(cwd, state)?.is_empty() {
        return Ok(true);
    }
    let app = has_scope(state, super::IMPLEMENTATION_SCOPES)
        || plan.files.iter().any(|file| {
            file == PROFILE
                || file == "package.json"
                || regex!(
                    r"^(?:apps|src|app|server|e2e|desktop|electron|packages|backend|frontend)/"
                )
                .is_match(file)
                || regex!(r"^[^/]+\.(?:[cm]?[jt]sx?|rs|py|html|vue|svelte)$").is_match(file)
        })
        || plan.files.is_empty()
        || state["roles"]
            .as_array()
            .is_some_and(|roles| roles.iter().any(|role| role == "release"));
    if !app {
        return Ok(false);
    }
    if local(cwd, PROFILE)?.is_some() || baseline(cwd, state, PROFILE)?.is_some() {
        return Ok(true);
    }
    Ok(matches!(plan.project, "product" | "adopted")
        && [baseline_pkg, package].iter().any(|pkg| {
            pkg["scripts"].as_object().is_some_and(|scripts| {
                scripts.keys().any(|key| {
                    regex!(r"^(start|dev|api|serve|preview|desktop|electron|tauri)(:|$)")
                        .is_match(key)
                })
            })
        }))
}

fn parse_json(body: &str) -> Result<Value> {
    serde_json::from_str(body)
        .map_err(|_| anyhow::anyhow!("Invalid application profile or proof JSON"))
}

fn requirements(cwd: &Path, state: &Value) -> Result<(IndexSet<String>, IndexSet<String>)> {
    let mut real = proposal(cwd, state)?.into_iter().collect::<IndexSet<_>>();
    ensure!(
        real.iter().all(|name| identifier(name)),
        "Invalid required real integration in proposal"
    );
    let mut recovery = IndexSet::new();
    for body in [baseline(cwd, state, PROFILE)?, local(cwd, PROFILE)?]
        .into_iter()
        .flatten()
    {
        let config = parse_json(&body)?;
        ensure!(
            config["version"].as_f64() == Some(1.0)
                && config.as_object().is_some_and(|fields| fields
                    .keys()
                    .all(|key| ["version", "real", "recovery"].contains(&key.as_str())))
                && ["real", "recovery"]
                    .iter()
                    .all(|key| config[key].is_null() || config[key].is_array()),
            "Invalid application profile"
        );
        for name in config["real"].as_array().into_iter().flatten() {
            let name = name
                .as_str()
                .filter(|name| identifier(name))
                .context("Invalid real integration in application profile")?;
            real.insert(name.to_owned());
        }
        for name in config["recovery"].as_array().into_iter().flatten() {
            let name = name
                .as_str()
                .filter(|name| ["data", "background"].contains(name))
                .context("Invalid recovery requirement in application profile")?;
            recovery.insert(name.to_owned());
        }
    }
    Ok((real, recovery))
}

fn count(value: &Value) -> Option<u64> {
    value
        .as_f64()
        .filter(|count| *count >= 0.0 && *count <= MAX_SAFE_INTEGER && count.fract() == 0.0)
        .map(|count| count as u64)
}

fn validate(
    cwd: &Path,
    state: &Value,
    report: &mut Value,
    sha: &str,
    evidence: Option<&Path>,
) -> Result<()> {
    let (mut required, recovery_required) = requirements(cwd, state)?;
    let dir = evidence.context("Missing application evidence directory")?;
    ensure!(
        regular(dir)?.is_some_and(|meta| meta.is_dir()),
        "Missing application evidence directory"
    );
    let body = local(dir, PROOF)?
        .context("Missing application proof. Run a launch and recovery probe during the check")?;
    let data = parse_json(&body)?;
    ensure!(
        data["version"].as_f64() == Some(1.0) && !sha.is_empty() && data["revision"] == sha,
        "Application proof belongs to another candidate"
    );
    let startup = &data["startup"];
    let status = count(&startup["status"])
        .filter(|status| (200..300).contains(status) && startup["ready"] == true)
        .context("Application startup did not reach ready")?;
    report["startup"] = json!({"ready":true,"status":status});
    let smoke = &data["smoke"];
    let (Some(action), Some(observed), true) = (
        note(&smoke["action"]),
        note(&smoke["observed"]),
        smoke["passed"] == true,
    ) else {
        anyhow::bail!("Missing or failed application smoke")
    };
    report["smoke"] = json!({"action":action,"observed":observed});
    let logs = &data["logs"];
    let source = note(&logs["source"])
        .filter(|_| count(&logs["errors"]) == Some(0))
        .context("Application logs missing or contain unexpected errors")?;
    report["logs"] = json!({"source":source,"errors":0});
    let recovery = &data["recovery"];
    let failed = count(&recovery["failed"]).context("Missing recovery failure count")?;
    report["recovery"] = json!({"failed":failed});
    ensure!(failed == 0, "Application recovery failed count {failed}");
    for (key, outcome) in [("data", "restored"), ("background", "completed")] {
        let row = &recovery[key];
        if !recovery_required.contains(key) && row == "not-applicable" {
            report["recovery"][key] = row.clone();
            continue;
        }
        let expected = count(&row["expected"])
            .filter(|expected| {
                *expected > 0
                    && count(&row[outcome]) == Some(*expected)
                    && (row["failed"].is_null() || count(&row["failed"]) == Some(0))
            })
            .with_context(|| format!("Missing or incomplete {key} recovery"))?;
        report["recovery"][key] = json!({"expected":expected, (outcome):expected});
    }
    let items = data["integrations"]
        .as_array()
        .filter(|items| items.len() <= 100)
        .context("Missing integration inventory")?;
    let mut seen = IndexSet::new();
    for item in items {
        let name = item["name"]
            .as_str()
            .filter(|name| identifier(name) && seen.insert(*name))
            .context("Invalid or duplicate integration observation")?;
        let mode = item["mode"]
            .as_str()
            .filter(|mode| ["real", "stub", "unverified"].contains(mode))
            .context("Invalid or duplicate integration observation")?;
        let passed = item["passed"] == true;
        let observed = note(&item["observed"]);
        let reason = note(&item["reason"]);
        let mut row = json!({"name":name,"mode":mode,"passed":passed});
        if let Some(observed) = observed {
            row["observed"] = json!(observed);
        }
        if let Some(reason) = reason {
            row["reason"] = json!(reason);
        }
        report["integrations"]
            .as_array_mut()
            .expect("integration report")
            .push(row);
        if mode == "real" && passed && observed.is_some() {
            required.shift_remove(name);
        } else {
            ensure!(
                !required.contains(name),
                "Required real integration {name} unavailable. {}",
                reason.unwrap_or("Obtain authorization and verify the actual provider outcome")
            );
            ensure!(
                reason.is_some() || (mode == "stub" && observed.is_some()),
                "Explain unverified integration {name}"
            );
        }
    }
    ensure!(
        required.is_empty(),
        "Missing required real integration {}",
        required.into_iter().collect::<Vec<_>>().join(", ")
    );
    report["status"] = json!("passed");
    Ok(())
}

pub(super) fn proof(
    cwd: &Path,
    state: &Value,
    actor: &mut Value,
    sha: &str,
    evidence: Option<&Path>,
) -> Option<String> {
    let report = &mut actor["application"];
    *report = json!({"status":"blocked","integrations":[]});
    let error = validate(cwd, state, report, sha, evidence).err()?;
    let reason = error.to_string();
    report["reason"] = json!(reason);
    Some(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_proof_requires_successful_startup_smoke_logs_and_recovery() -> Result<()> {
        let root = tempfile::tempdir()?;
        let cwd = root.path();
        let state = json!({"change":"save-task"});
        let mut actor = json!({});
        let file = cwd.join(PROOF);
        let valid = json!({
            "version":1, "revision":"head", "startup":{"status":200,"ready":true},
            "smoke":{"action":"Reopen the saved title","observed":"One saved title","passed":true},
            "logs":{"source":"browser and process","errors":0},
            "recovery":{"failed":0,"data":{"expected":2,"restored":2},"background":{"expected":3,"completed":3}},
            "integrations":[{"name":"local","mode":"real","passed":true,"observed":"Read back two saved rows"}]
        });
        for (field, value, message) in [
            ("startup", json!({"status":500,"ready":true}), "startup"),
            ("smoke", json!({"passed":true}), "smoke"),
            ("logs", json!({"source":"backend","errors":1}), "logs"),
            ("recovery", json!({"failed":3}), "failed count 3"),
            (
                "recovery",
                json!({"failed":0,"data":{"expected":2,"restored":1}}),
                "data",
            ),
            (
                "recovery",
                json!({"failed":0,"data":"not-applicable","background":{"expected":2,"completed":1}}),
                "background",
            ),
        ] {
            let mut invalid = valid.clone();
            invalid[field] = value;
            fs::write(&file, serde_json::to_vec(&invalid)?)?;
            let error = proof(cwd, &state, &mut actor, "head", Some(cwd))
                .context("Invalid proof passed")?;
            assert!(error.contains(message), "{error}");
        }
        fs::write(&file, serde_json::to_vec(&valid)?)?;
        assert!(proof(cwd, &state, &mut actor, "head", Some(cwd)).is_none());

        #[cfg(unix)]
        {
            let original = cwd.join("original.json");
            fs::rename(&file, &original)?;
            std::os::unix::fs::symlink(original, &file)?;
            assert!(
                proof(cwd, &state, &mut actor, "head", Some(cwd))
                    .is_some_and(|error| error.contains("Missing application proof"))
            );
        }
        Ok(())
    }

    #[test]
    fn only_runnable_product_work_requires_application_proof() -> Result<()> {
        let root = tempfile::tempdir()?;
        let cwd = root.path();
        let state = json!({"change":"save-task"});
        let package = json!({"scripts":{"start":"node server.mjs"}});
        let docs =
            super::super::focused_plan("product", &state, vec!["docs/notes.md".to_owned()], false);
        let source = super::super::focused_plan(
            "product",
            &state,
            vec!["apps/web/src/app.tsx".to_owned()],
            false,
        );
        assert!(!required(cwd, &state, &docs, &Value::Null, &package)?);
        assert!(!required(cwd, &state, &source, &Value::Null, &Value::Null)?);
        assert!(required(cwd, &state, &source, &Value::Null, &package)?);
        fs::create_dir(cwd.join(".broccoli"))?;
        fs::write(cwd.join(PROFILE), "{}")?;
        assert!(required(cwd, &state, &source, &Value::Null, &Value::Null)?);
        assert!(
            proof(cwd, &state, &mut json!({}), "head", Some(cwd))
                .is_some_and(|error| error.contains("profile"))
        );
        Ok(())
    }

    #[test]
    fn uses_fresh_proof_and_preserves_baseline_and_declared_requirements() -> Result<()> {
        let root = tempfile::tempdir()?;
        let cwd = root.path();
        super::super::required_git(cwd, &["init", "-q"])?;
        fs::create_dir(cwd.join(".broccoli"))?;
        fs::write(
            cwd.join(PROFILE),
            r#"{"version":1,"real":["baseline"],"recovery":["data"]}"#,
        )?;
        super::super::required_git(cwd, &["add", "."])?;
        super::super::required_git(
            cwd,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.test",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "fixture",
            ],
        )?;
        let head = super::super::git_text(cwd, &["rev-parse", "HEAD"])?;
        let sha = head.trim();
        let state = json!({"change":"sample","verificationBase":sha});
        fs::write(
            cwd.join(PROFILE),
            r#"{"version":1,"real":["current"],"recovery":["background"]}"#,
        )?;
        fs::create_dir_all(cwd.join("changes/sample"))?;
        fs::write(
            cwd.join("changes/sample/proposal.md"),
            "Required real integration: declared\n```md\nRequired real integration: example\n```\n<!-- Required real integration: hidden -->\n",
        )?;
        let evidence = tempfile::tempdir()?;
        let mut data = json!({
            "version":1,"revision":sha,
            "startup":{"ready":true,"status":200},
            "smoke":{"passed":true,"action":"Read fixture","observed":"Returned one record"},
            "logs":{"source":"Fixture stream","errors":0},
            "recovery":{"failed":0,"data":{"expected":2,"restored":2},"background":{"expected":1,"completed":1}},
            "integrations":[
                {"name":"baseline","mode":"real","passed":true,"observed":"Read saved result"},
                {"name":"current","mode":"real","passed":true,"observed":"Read saved result"},
                {"name":"declared","mode":"real","passed":true,"observed":"Read saved result"}
            ]
        });
        let mut actor = json!({});
        assert_eq!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path())).as_deref(),
            Some("Missing application proof. Run a launch and recovery probe during the check")
        );
        let file = evidence.path().join(PROOF);
        fs::write(&file, serde_json::to_vec(&data)?)?;
        assert_eq!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path())),
            None
        );
        assert_eq!(actor["application"]["status"], "passed");
        assert_eq!(actor["application"]["recovery"]["data"]["restored"], 2);
        assert_eq!(
            proof(cwd, &state, &mut actor, "different", Some(evidence.path())).as_deref(),
            Some("Application proof belongs to another candidate")
        );
        data["integrations"][0] =
            json!({"name":"baseline","mode":"stub","passed":true,"observed":"Mock result"});
        fs::write(&file, serde_json::to_vec(&data)?)?;
        assert!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path())).is_some_and(
                |error| error.contains("Required real integration baseline unavailable")
            )
        );
        for (recovery, part) in [
            (json!({"failed":0}), "data"),
            (
                json!({"failed":0,"data":{"expected":1,"restored":1}}),
                "background",
            ),
        ] {
            let mut incomplete = data.clone();
            incomplete["recovery"] = recovery;
            fs::write(&file, serde_json::to_vec(&incomplete)?)?;
            assert!(
                proof(cwd, &state, &mut actor, sha, Some(evidence.path()))
                    .is_some_and(|error| error.contains(part))
            );
        }
        for mode in ["stub", "unverified"] {
            data["integrations"][0] =
                json!({"name":"baseline","mode":mode,"reason":"No credentials"});
            fs::write(&file, serde_json::to_vec(&data)?)?;
            let error = proof(cwd, &state, &mut actor, sha, Some(evidence.path()))
                .context("Required integration passed without real evidence")?;
            assert!(error.contains("baseline") && error.contains("No credentials"));
            assert_eq!(actor["application"]["status"], "blocked");
        }
        data["integrations"][0] =
            json!({"name":"baseline","mode":"real","passed":true,"observed":"Read saved result"});
        let declared = data["integrations"].as_array_mut().unwrap().pop().unwrap();
        fs::write(&file, serde_json::to_vec(&data)?)?;
        assert!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path()))
                .is_some_and(|error| error.contains("declared"))
        );
        data["integrations"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"declared","mode":"real","passed":true}));
        fs::write(&file, serde_json::to_vec(&data)?)?;
        assert!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path()))
                .is_some_and(|error| error.contains("declared"))
        );
        data["integrations"][2] = declared;
        data["recovery"]["background"] = json!("not-applicable");
        fs::write(&file, serde_json::to_vec(&data)?)?;
        assert_eq!(
            proof(cwd, &state, &mut actor, sha, Some(evidence.path())).as_deref(),
            Some("Missing or incomplete background recovery")
        );
        Ok(())
    }
}
