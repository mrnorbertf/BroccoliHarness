use super::{V, owner};
use anyhow::{Context, Result, ensure};
use indexmap::IndexMap;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};

fn applies(role: &str, stage: &str, route: &str) -> bool {
    match role {
        "explorer" if route == "research" => stage == "collect",
        "explorer" => matches!(stage, "discovery" | "diagnose" | "collect"),
        "contract" => matches!(stage, "verify" | "compare"),
        "reviewer" => stage == "verify",
        "release" => stage == "deliver",
        _ => false,
    }
}

pub(super) fn validate_roles(state: &V, stages: &[String]) -> Result<()> {
    let Some(roles) = state.get("roles") else {
        return Ok(());
    };
    let roles = roles
        .as_array()
        .filter(|roles| !roles.is_empty())
        .context("Expected unique entries in --roles")?;
    let route = state["route"].as_str().unwrap_or_default();
    let mut seen = HashSet::new();
    for role in roles {
        let role = role.as_str().context("Expected a role name")?;
        ensure!(seen.insert(role), "Expected unique entries in --roles");
        ensure!(
            stages.iter().any(|stage| applies(role, stage, route)),
            "Role {role} is unavailable on route {route}"
        );
    }
    Ok(())
}

pub(super) fn required_roles(state: &V) -> Vec<&str> {
    let stage = state["stage"].as_str().unwrap_or_default();
    let route = state["route"].as_str().unwrap_or_default();
    state["roles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(V::as_str)
        .filter(|role| applies(role, stage, route))
        .collect()
}

fn truthy(value: &V) -> bool {
    match value {
        V::Null => false,
        V::Bool(value) => *value,
        V::String(value) => !value.is_empty(),
        V::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        _ => true,
    }
}

fn observed_reviewer(
    root: &Path,
    state: &V,
    attempt: i64,
    start: Option<&V>,
    job: &V,
) -> Result<bool> {
    let Some(id) = state["change"].as_str().filter(|id| !id.is_empty()) else {
        return Ok(true);
    };
    let mut bytes = id.bytes();
    ensure!(
        id.len() <= 63
            && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
            && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
        "Invalid task ID"
    );
    let path = root.join(".work").join(format!("{id}.events"));
    match fs::symlink_metadata(&path) {
        Ok(stat) if stat.is_file() => {}
        Ok(_) => return Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error.into()),
    }

    let text = fs::read(&path)?;
    let events: Vec<V> = String::from_utf8_lossy(&text)
        .lines()
        .filter_map(|line| serde_json::from_str::<V>(line).ok())
        .filter(|event| {
            event["stage"] == state["stage"]
                && event["attempt"] == attempt
                && matches!(event["action"].as_str(), Some("spawn" | "stop"))
                && event["agent"] != "lead"
        })
        .collect();
    if events.is_empty() {
        return Ok(true);
    }
    let Some(start) =
        start.filter(|start| truthy(&start["context"]) && start["context"] == job["context"])
    else {
        return Ok(false);
    };
    let matching: Vec<_> = events
        .iter()
        .filter(|event| event["agent"] == job["agent"] && event["context"] == start["context"])
        .collect();
    let Some(launch) = matching
        .iter()
        .rposition(|event| event["action"] == "spawn")
    else {
        return Ok(false);
    };
    Ok(matching[launch]["role"] == "reviewer"
        && matching[launch + 1..]
            .iter()
            .any(|event| event["action"] == "stop"))
}

fn check_at(root: &Path, state: &V, sha: &str, owner: Option<&str>) -> Result<()> {
    let mut required = required_roles(state);
    let team = state["mode"] == "team";
    let history = state["history"].as_array().context("Invalid checkpoint")?;
    let attempt = history
        .iter()
        .rposition(|event| !matches!(event["action"].as_str(), Some("work" | "finish" | "cancel")));
    let current = &history[attempt.map_or(0, |index| index + 1)..];
    let crew: HashMap<_, _> = current
        .iter()
        .enumerate()
        .map(|(index, event)| (event["agent"].as_str(), index))
        .collect();
    if team {
        let owner = owner.context("Missing stage owner")?;
        if state["stage"] == "verify" && owner == "qa" {
            required.insert(0, owner);
        } else if owner != "lead" {
            ensure!(
                crew.values().any(|&index| {
                    let job = &current[index];
                    job["agent"] != "lead"
                        && job["role"] == owner
                        && job["action"] == "finish"
                        && (required.is_empty() || job["revision"] == sha)
                }),
                "Team requires a result from subagent {owner} for this stage and revision"
            );
        }
    }
    for role in required {
        let jobs: IndexMap<_, _> = current
            .iter()
            .enumerate()
            .filter(|(_, event)| event["role"] == role)
            .map(|(index, event)| (event["agent"].as_str(), index))
            .collect();
        let mut fresh = false;
        for (agent, index) in jobs {
            let job = &current[index];
            if team && (agent == Some("lead") || crew.get(&agent) != Some(&index)) {
                continue;
            }
            if job["action"] != "finish" || job["revision"] != sha {
                continue;
            }
            let start_index = current.iter().rposition(|event| {
                event["action"] == "work" && event["agent"] == job["agent"] && event["role"] == role
            });
            let start = start_index.map(|index| &current[index]);
            if truthy(&job["eventId"]) {
                let repeated = current.iter().enumerate().any(|(index, event)| {
                    Some(index) != start_index
                        && event["agent"] == job["agent"]
                        && event["action"] == "work"
                });
                if !start.is_some_and(|start| {
                    truthy(&start["eventId"])
                        && (!(repeated || truthy(&job["launchId"]))
                            || job["launchId"] == start["eventId"])
                }) {
                    continue;
                }
            }
            if (truthy(&state["adaptive"]) || truthy(&state["recovery"])) && role == "reviewer" {
                if !observed_reviewer(
                    root,
                    state,
                    attempt.map_or(-1, |index| index as i64),
                    start,
                    job,
                )? || agent == Some("lead")
                    || history.iter().any(|event| {
                        event["agent"] == job["agent"] && event["role"] == "implementer"
                    })
                {
                    continue;
                }
                // A client observed run cannot be completed with a manually recorded review.
                if history
                    .iter()
                    .any(|event| truthy(&event["eventId"]) && truthy(&event["agent"]))
                    && !(start.is_some_and(|start| truthy(&start["eventId"]))
                        && truthy(&job["eventId"]))
                {
                    continue;
                }
            }
            if start.is_some_and(|start| start["revision"] == sha) {
                fresh = true;
                break;
            }
        }
        ensure!(
            fresh,
            "Missing result from {}{role} for the current attempt and revision. Use work and finish.",
            if team { "subagent " } else { "" }
        );
    }
    Ok(())
}

pub(super) fn check(state: &V, sha: &str) -> Result<()> {
    let owner = if state["mode"] == "team" {
        Some(owner(
            state["stage"].as_str().context("Invalid checkpoint")?,
        )?)
    } else {
        None
    };
    check_at(Path::new("."), state, sha, owner.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    fn reviewed() -> V {
        json!({"change":"sample","route":"feature","stage":"verify","mode":"solo","roles":["reviewer"],
        "adaptive":{},"history":[
            {"action":"pass","stage":"implement"},
            {"action":"work","role":"reviewer","agent":"review","revision":"rev","eventId":"start","context":"sample"},
            {"action":"finish","role":"reviewer","agent":"review","revision":"rev","eventId":"finish","context":"sample"}
        ]})
    }

    #[test]
    fn reviewer_requires_the_observed_stop_after_the_current_launch() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let journal = root.join(".work/sample.events");
        fs::create_dir(root.join(".work")).unwrap();
        let event = |action| json!({"agent":"review","context":"sample","stage":"verify","attempt":0,"action":action,"role":"reviewer"});
        let state = reviewed();
        fs::write(&journal, format!("{}\n{}\n", event("stop"), event("spawn"))).unwrap();
        assert!(check_at(root, &state, "rev", None).is_err());
        for (field, value) in [
            ("context", json!("other")),
            ("agent", json!("invented")),
            ("attempt", json!(2)),
            ("role", json!("qa")),
        ] {
            let mut launch = event("spawn");
            launch[field] = value;
            fs::write(&journal, format!("{launch}\n{}\n", event("stop"))).unwrap();
            assert!(
                check_at(root, &state, "rev", None)
                    .unwrap_err()
                    .to_string()
                    .contains("reviewer")
            );
        }
        fs::write(&journal, format!("{}\n{}\n", event("spawn"), event("stop"))).unwrap();
        assert!(check_at(root, &state, "rev", None).is_ok());
        assert!(check_at(root, &state, "other", None).is_err());
    }

    #[test]
    fn adaptive_reviewer_must_be_independent_and_have_a_paired_client_result() -> Result<()> {
        let directory = tempdir()?;
        let root = directory.path();
        let mut state = reviewed();
        state["history"].as_array_mut().unwrap().insert(
            0,
            json!({
                "action":"work", "role":"implementer", "agent":"writer", "eventId":"implementation"
            }),
        );
        for agent in ["lead", "writer"] {
            state["history"][2]["agent"] = json!(agent);
            state["history"][3]["agent"] = json!(agent);
            assert!(
                check_at(root, &state, "rev", None)
                    .unwrap_err()
                    .to_string()
                    .contains("reviewer")
            );
        }

        state["history"][2]["agent"] = json!("reader");
        state["history"][3]["agent"] = json!("reader");
        state["history"][2]["eventId"] = V::Null;
        assert!(
            check_at(root, &state, "rev", None)
                .unwrap_err()
                .to_string()
                .contains("reviewer")
        );
        state["history"][2]["eventId"] = json!("start");
        check_at(root, &state, "rev", None)
    }

    #[test]
    fn qa_on_team_requires_the_same_agent_and_revision_for_work_and_finish() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let mut state = json!({"mode":"team","stage":"verify","history":[
            {"action":"pass"},
            {"action":"work","role":"qa","agent":"test","revision":"prior"},
            {"action":"finish","role":"qa","agent":"test","revision":"rev"}
        ]});
        assert!(check_at(root, &state, "rev", Some("qa")).is_err());
        state["history"][1]["revision"] = json!("rev");
        assert!(check_at(root, &state, "rev", Some("qa")).is_ok());
        state["history"][2]["agent"] = json!("lead");
        assert!(check_at(root, &state, "rev", Some("qa")).is_err());
    }

    #[test]
    fn repeated_launch_needs_the_event_id_of_the_most_recent_work() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        let mut state = reviewed();
        state["history"].as_array_mut().unwrap().insert(1, json!({
            "action":"work","role":"reviewer","agent":"review","revision":"rev","eventId":"prior","context":"sample"
        }));
        assert!(check_at(root, &state, "rev", None).is_err());
        state["history"][3]["launchId"] = json!("start");
        assert!(check_at(root, &state, "rev", None).is_ok());
    }

    #[test]
    fn reassigned_agent_leaves_another_valid_review_intact() -> Result<()> {
        let fixture = tempdir()?;
        let events: Vec<_> = [
            ("q", "qa"),
            ("a", "contract"),
            ("b", "contract"),
            ("b", "reviewer"),
        ]
        .into_iter()
        .flat_map(|(agent, role)| {
            ["work", "finish"].map(
                |action| json!({"agent":agent, "role":role, "action":action, "revision":"current"}),
            )
        })
        .collect();
        let mut state = json!({"stage":"verify","route":"feature","roles":["contract","reviewer"],
            "mode":"team","history":events});
        check_at(fixture.path(), &state, "current", Some("qa"))?;
        state["history"][2]["revision"] = json!("old");
        assert!(
            check_at(fixture.path(), &state, "current", Some("qa"))
                .unwrap_err()
                .to_string()
                .contains("contract")
        );
        state["mode"] = json!("auto");
        state["history"][4]["revision"] = json!("old");
        assert!(
            check_at(fixture.path(), &state, "current", None)
                .unwrap_err()
                .to_string()
                .contains("contract")
        );
        Ok(())
    }

    #[test]
    fn team_qa_must_cover_current_candidate_with_or_without_additional_review() -> Result<()> {
        let fixture = tempdir()?;
        let events: Vec<_> = ["qa", "contract"]
            .into_iter()
            .flat_map(|role| {
                ["work", "finish"].map(
                    |action| json!({"agent":role, "role":role, "action":action, "revision":"B"}),
                )
            })
            .collect();
        for roles in [V::Null, json!(["contract"])] {
            let mut state = json!({"route":"bugfix","stage":"verify","mode":"team",
                "roles":roles,"history":events});
            for index in 0..2 {
                state["history"][index]["revision"] = json!("A");
                assert!(
                    check_at(fixture.path(), &state, "B", Some("qa"))
                        .unwrap_err()
                        .to_string()
                        .contains("qa")
                );
                state["history"][index]["revision"] = json!("B");
            }
            check_at(fixture.path(), &state, "B", Some("qa"))?;
        }
        Ok(())
    }
}
