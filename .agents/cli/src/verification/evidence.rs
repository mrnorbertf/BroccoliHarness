use super::{Environment, Path, Plan, Value, fs, json, regular};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, ffi::OsStr};

fn run_name(name: &str) -> bool {
    regex!(r"^run-[a-zA-Z0-9_-]+$").is_match(name)
}

fn digest(value: &Value) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

pub(super) fn key(
    state: &Value,
    cwd: &Path,
    sha: &str,
    plan: &Plan,
    roadmap: &str,
    versions: &BTreeMap<String, String>,
    env: &Environment,
) -> Result<String> {
    // Bind native previews to this runner implementation. Older JavaScript
    // cache records remain readable and are recomputed across runtimes.
    let binary = fs::read(env::current_exe()?)?;
    let runner = format!("{:x}", Sha256::digest(binary));
    let environment = env
        .iter()
        .filter(|(key, _)| key.as_os_str() != OsStr::new("BROCCOLI_FAILED_CHECKS"))
        .map(|(key, value)| json!([key.as_encoded_bytes(), value.as_encoded_bytes()]))
        .collect::<Vec<_>>();
    digest(&json!([
        runner,
        state["change"],
        cwd,
        sha,
        [
            plan.level,
            plan.project,
            plan.live,
            plan.reason,
            plan.groups,
            plan.files,
            plan.scenarios,
            plan.missing_implementation
        ],
        state["verificationBase"],
        [
            state["mode"],
            state["scope"],
            state["roles"],
            state["adaptive"]["risk"],
            state["adaptive"]["gates"]
        ],
        roadmap,
        versions,
        env::consts::OS,
        env::consts::ARCH,
        environment
    ]))
}

pub(super) fn evidence_digest(root: &Path, id: &str, name: &str) -> Result<Option<String>> {
    if !run_name(name) || !regex!(r"^[a-z][a-z0-9-]{0,62}$").is_match(id) {
        return Ok(None);
    }
    let mut dir = root.to_owned();
    for component in [".work", "reports", id, name] {
        dir.push(component);
        if regular(&dir)?.is_none_or(|metadata| !metadata.is_dir()) {
            return Ok(None);
        }
    }
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by(|left, right| {
        left.file_name()
            .to_string_lossy()
            .encode_utf16()
            .cmp(right.file_name().to_string_lossy().encode_utf16())
    });
    let mut hash = Sha256::new();
    for entry in entries {
        if !entry.file_type()?.is_file() {
            return Ok(None);
        }
        let name = entry.file_name();
        let name = name.to_str().context("Invalid evidence file name")?;
        hash.update(serde_json::to_vec(name)?);
        hash.update(fs::read(entry.path())?);
    }
    Ok(Some(format!("{:x}", hash.finalize())))
}

pub(super) fn valid(root: &Path, id: &str, record: &Value, key: &str) -> bool {
    if record["key"] != key {
        return false;
    }
    let Some(cached_steps) = record["steps"].as_array().filter(|steps| !steps.is_empty()) else {
        return false;
    };
    let Some(sources) = record["sources"].as_object() else {
        return false;
    };
    let Some(evidence) = record["evidence"]
        .as_str()
        .filter(|name| sources.contains_key(*name))
    else {
        return false;
    };
    let Some(complete) = record["complete"].as_bool() else {
        return false;
    };
    let mut payload = record.clone();
    payload
        .as_object_mut()
        .expect("cache record")
        .shift_remove("checksum");
    if !digest(&payload).is_ok_and(|checksum| record["checksum"] == checksum) || !run_name(evidence)
    {
        return false;
    }
    let mut names = indexmap::IndexSet::new();
    cached_steps.iter().all(|step| {
        step["name"].as_str().is_some_and(|name| names.insert(name))
            && (step["status"] == "reused"
                && step["sourceEvidence"]
                    .as_str()
                    .is_some_and(|name| sources.contains_key(name))
                || (!complete && step["status"] == "failed"))
    }) && sources.iter().all(|(name, hash)| {
        hash.as_str().is_some_and(|hash| {
            evidence_digest(root, id, name).is_ok_and(|current| current.as_deref() == Some(hash))
        })
    })
}

pub(super) fn record(
    root: &Path,
    id: &str,
    key: &str,
    actor: &Value,
    complete: bool,
    previous: Option<&Value>,
) -> Result<Option<Value>> {
    let Some(evidence) = actor["evidence"].as_str() else {
        return Ok(None);
    };
    let Some(captures) = evidence_digest(root, id, evidence)? else {
        return Ok(None);
    };
    if previous.is_some_and(|record| !valid(root, id, record, key)) {
        return Ok(None);
    }
    let mut sources = json!({evidence: captures});
    let mut results = Vec::new();
    for step in actor["verification"]["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .skip(1)
    {
        let mut row = step.clone();
        if step["status"] == "failed" {
            results.push(row);
            continue;
        }
        let source = step["sourceEvidence"].as_str().unwrap_or(evidence);
        if source != evidence {
            let Some(hash) = previous.and_then(|record| record["sources"].get(source)) else {
                return Ok(None);
            };
            sources[source] = hash.clone();
        }
        row["status"] = json!("reused");
        row["sourceEvidence"] = json!(source);
        results.push(row);
    }
    if results.is_empty() {
        return Ok(None);
    }
    let timing = &actor["verification"];
    let mut record = json!({"key":key,"complete":complete,"sources":sources,"evidence":evidence,
        "durationMs":timing.get("sourceDurationMs").unwrap_or(&timing["durationMs"]),"steps":results});
    record["checksum"] = json!(digest(&record)?);
    Ok(Some(record))
}

fn rust_name(name: &str) -> String {
    regex!(r"[^\p{L}\p{N}]+")
        .replace_all(&name.to_lowercase(), "_")
        .trim_matches('_')
        .to_owned()
}

pub(super) struct ManualObservation {
    name: Option<String>,
    observation: String,
}

pub(super) fn manual_exceptions(
    values: &[String],
    names: &[String],
) -> Result<Vec<ManualObservation>> {
    let mut manual: Vec<ManualObservation> = Vec::new();
    for value in values {
        let matched = names.iter().rev().find_map(|name| {
            value
                .strip_prefix(name)
                .and_then(|suffix| suffix.strip_prefix('='))
                .map(|note| (name, note))
        });
        let (name, observation) = matched.map_or((None, value.as_str()), |(name, note)| {
            (Some(name.clone()), note)
        });
        let observation = observation.trim();
        anyhow::ensure!(
            (names.is_empty() || name.is_some())
                && !observation.is_empty()
                && manual.iter().all(|row| row.name != name),
            "Use one --manual 'Scenario=observation' per exact title, or --manual 'observation' without scenarios"
        );
        manual.push(ManualObservation {
            name,
            observation: observation.to_owned(),
        });
    }
    Ok(manual)
}

pub(super) fn scenarios(
    id: &str,
    names: &[String],
    steps: &[Value],
    manual: &[ManualObservation],
) -> Vec<Value> {
    let prefix = format!("[{id}] ");
    let module = id.replace('-', "_");
    let candidates = steps
        .iter()
        .filter(|step| matches!(step["status"].as_str(), Some("passed" | "reused")))
        .flat_map(|step| {
            step["passedTests"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(move |test| (step, test))
        })
        .collect::<Vec<_>>();
    let names = if names.is_empty() {
        vec![None]
    } else {
        names.iter().map(|name| Some(name.as_str())).collect()
    };
    names
        .iter()
        .map(|name| {
            let slug = name.map(rust_name);
            let matched = candidates.iter().find(|(step, test)| {
                let cargo = match step["name"].as_str() {
                    Some("Rust tests") => true,
                    Some("Workspace tests" | "Harness tests") => !test.starts_with('['),
                    _ => false,
                };
                if !cargo {
                    return test.strip_prefix(&prefix).is_some_and(|title| {
                        name.map_or_else(|| !title.trim().is_empty(), |name| name == title)
                    });
                }
                let mut parts = test.rsplit("::");
                let leaf = parts.next().unwrap_or_default();
                if parts.next() != Some(&module) || leaf.is_empty() {
                    return false;
                }
                slug.as_deref().is_none_or(|slug| {
                    !slug.is_empty()
                        && leaf == slug
                        && names
                            .iter()
                            .filter(|other| other.is_some_and(|other| rust_name(other) == slug))
                            .count()
                            == 1
                })
            });
            let observation = manual.iter().find(|row| row.name.as_deref() == *name);
            match (matched, observation) {
                (Some((step, test)), Some(note)) => json!({"name":name,"observation":note.observation,"test":test,"suite":step["name"],"status":step["status"]}),
                (Some((step, test)), None) => json!({"name":name,"test":test,"suite":step["name"],"status":step["status"]}),
                (None, Some(note)) => json!({"name":name,"observation":note.observation,"status":"manual"}),
                (None, None) => json!({"name":name,"status":"missing"}),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_cache_to_evidence_files_and_checksums() -> Result<()> {
        let root = tempfile::tempdir()?;
        let stored = root.path().join(".work/reports/demo/run-fixture");
        fs::create_dir_all(&stored)?;
        fs::write(stored.join("proof"), "first")?;
        let actor = json!({"evidence":"run-fixture","verification":{"durationMs":12,"steps":[
            {"name":"Preflight","status":"passed","durationMs":1},
            {"name":"Harness tests","status":"passed","durationMs":11,"passedTests":["[demo] Shows result"]}
        ]}});
        let result =
            record(root.path(), "demo", "key", &actor, true, None)?.context("Expected cache")?;
        assert!(valid(root.path(), "demo", &result, "key"));
        assert!(!valid(root.path(), "demo", &result, "different"));
        let mut altered = result.clone();
        altered["steps"][0]["passedTests"] = json!(["[demo] Fabricated"]);
        assert!(!valid(root.path(), "demo", &altered, "key"));
        fs::write(stored.join("proof"), "changed")?;
        assert!(!valid(root.path(), "demo", &result, "key"));
        Ok(())
    }

    #[test]
    fn matches_only_exact_active_tests_and_unambiguous_rust_names() {
        let steps = [
            json!({"name":"Harness tests","status":"passed","passedTests":["[demo] Exact title","[other] Missing"]}),
            json!({"name":"Rust tests","status":"reused","passedTests":["demo::same_title"]}),
            json!({"name":"Workspace tests","status":"failed","passedTests":["[demo] Missing"]}),
        ];
        let names = ["Exact title", "Missing", "Same title", "Same-title"].map(str::to_owned);
        let rows = scenarios("demo", &names, &steps, &[]);
        assert_eq!(rows[0]["status"], "passed");
        for row in &rows[1..] {
            assert_eq!(row["status"], "missing");
        }
        assert_eq!(
            scenarios("demo", &["Same title".to_owned()], &steps, &[])[0]["status"],
            "reused"
        );
    }
    #[test]
    fn matches_harness_native_evidence_to_its_exact_scenario_title() {
        let steps = [json!({
            "name":"Rust tests",
            "status":"passed",
            "passedTests":["roadmap::rust_test_runtime::selects_eligible_goals"]
        })];
        let names = ["Selects eligible goals", "Rejects invalid links"].map(str::to_owned);
        let rows = scenarios("rust-test-runtime", &names, &steps, &[]);
        assert_eq!(rows[0]["status"], "passed");
        assert_eq!(rows[0]["suite"], "Rust tests");
        assert_eq!(rows[1]["status"], "missing");
        assert_eq!(
            scenarios("unrelated", &names, &steps, &[])[0]["status"],
            "missing"
        );
    }

    #[test]
    fn untitled_scenario_requires_evidence_for_the_exact_task() {
        for (title, status) in [
            ("[demo-extra] Free text", "missing"),
            ("[demo] Free text", "passed"),
        ] {
            let steps = [json!({"name":"Web checks","status":"passed","passedTests":[title]})];
            assert_eq!(scenarios("demo", &[], &steps, &[])[0]["status"], status);
        }
    }

    #[test]
    fn manual_observations_require_exact_unique_names_and_preserve_test_status() -> Result<()> {
        let names = ["One", "Two"].map(str::to_owned);
        let manual = manual_exceptions(&["Two=Checked on device".to_owned()], &names)?;
        let rows = scenarios("demo", &names, &[], &manual);
        assert_eq!(rows[0]["status"], "missing");
        assert_eq!(rows[1]["status"], "manual");
        let passing = [json!({"name":"Web checks","status":"passed","passedTests":["[demo] Two"]})];
        let rows = scenarios("demo", &names, &passing, &manual);
        assert_eq!(rows[1]["status"], "passed");
        assert_eq!(rows[1]["observation"], "Checked on device");
        let overlapping = ["Filter", "Filter=active"].map(str::to_owned);
        let manual = manual_exceptions(&["Filter=active=Selected".to_owned()], &overlapping)?;
        assert_eq!(manual[0].name.as_deref(), Some("Filter=active"));
        assert_eq!(manual[0].observation, "Selected");
        for invalid in [
            &["Unknown=observed"][..],
            &["One= "],
            &["One=a", "One=b"],
            &["ok"],
        ] {
            let invalid = invalid
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<_>>();
            assert!(manual_exceptions(&invalid, &names).is_err());
        }
        Ok(())
    }
}
