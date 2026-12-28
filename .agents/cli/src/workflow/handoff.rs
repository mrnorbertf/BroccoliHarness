use super::*;
use crate::plan::{Project, existing_guidance, resolve_extensions};
use indexmap::IndexMap;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

fn digest(v: &V) -> String {
    format!("{:x}", Sha256::digest(v.to_string()))
}
fn context(s: &V, root: &Path, registry: &V, known: Option<&String>) -> Result<V> {
    let project = Project(root);
    let ext = resolve_extensions(&project)?;
    let scope = list(&s["scope"]);
    let paths = list(&s["adaptive"]["inputs"]["files"]);
    let inputs = paths
        .iter()
        .map(|p| {
            Ok(digest(&json!(
                project.read(p.as_str().context("Invalid path")?)?
            )))
        })
        .collect::<Result<Vec<_>>>()?;
    let scopes = scope.iter().filter_map(V::as_str).collect();
    let lessons = existing_guidance(&project, &scopes, registry, 4)?;
    let mut guides = vec![];
    for path in ext
        .knowledge
        .iter()
        .map(String::as_str)
        .chain(["AGENTS.md", ".agents/CONTEXT.md"])
        .chain(list(&s["adaptive"]["skills"]).iter().filter_map(V::as_str))
    {
        guides.push(json!({"path":path,"digest":digest(&json!(project.read(path)?))}));
    }
    let identity = json!([
        root,
        s["change"],
        s["route"],
        s["workflow"],
        ext.digest,
        s["adaptive"]["gates"],
        inputs
    ]);
    let content =
        json!({"goal":s["goal"],"scope":scope,"paths":paths,"guides":guides,"lessons":lessons});
    let bytes = content.to_string().len();
    if bytes > 16384 {
        return Ok(json!({"reused":false,"omitted":true,"bytes":bytes}));
    }
    let key = digest(&json!([identity, content]));
    Ok(if known == Some(&key) {
        json!({"key":key,"bytes":bytes,"reused":true})
    } else {
        json!({"key":key,"bytes":bytes,"reused":false,"content":content})
    })
}
pub(super) fn public(v: &V) -> bool {
    static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)[\x00-\x1f]|\.work[\\/]|(?:^|\s)(?:~|[A-Za-z]:)?[\\/]|\b(?:APPROVED|BLOCKED|REJECTED|Bearer|password|secret|api[_-]?key|token)\b").expect("public text")
    });
    v.as_str().is_some_and(|s| {
        !s.trim().is_empty() && s.encode_utf16().count() <= 300 && !PRIVATE.is_match(s)
    })
}
fn attempt(s: &V) -> i64 {
    list(&s["history"])
        .iter()
        .rposition(|v| !matches!(v["action"].as_str(), Some("work" | "finish" | "cancel")))
        .map_or(-1, |i| i as i64)
}

fn snapshot(s: &mut V, revision: &str) {
    let index = attempt(s);
    let qa = &s["qa"];
    if qa["change"] != s["change"] || qa["revision"] != revision || qa["attempt"] != index {
        s["qa"] = json!({"change":s["change"],"revision":revision,"attempt":index,"matches":[],"lead":[]});
    }
}

pub(super) fn preview(s: &mut V, revision: &str, scenarios: &V) {
    snapshot(s, revision);
    s["qa"]["matches"]=V::Array(list(scenarios).iter().filter(|row|
        row["test"].as_str().is_some_and(|test| !test.is_empty()) &&
        matches!(row["status"].as_str(),Some("passed"|"reused"))
    ).map(|row|json!({"criterion":row["name"],"check":format!("{} · {}",row["suite"].as_str().unwrap_or_default(),row["test"].as_str().unwrap_or_default())})).collect());
}

pub(super) fn observe(s: &mut V, revision: &str, args: &[String]) -> Result<()> {
    ensure!(
        s["stage"] == "verify"
            && s["status"] == "active"
            && args.len() == 2
            && has(&s["scenarios"], &args[0])
            && public(&json!(args[1])),
        "Use workflow observe ID 'Scenario' 'Public observation' during verification"
    );
    snapshot(s, revision);
    let rows = s["qa"]["lead"]
        .as_array_mut()
        .context("Invalid QA observations")?;
    rows.retain(|row| row["criterion"] != args[0]);
    rows.push(json!({"criterion":args[0],"observation":args[1]}));
    Ok(())
}

fn qa(s: &V, attempt: i64, revision: &str) -> V {
    let snap = &s["qa"];
    let fresh =
        snap["change"] == s["change"] && snap["attempt"] == attempt && snap["revision"] == revision;
    let names = list(&s["scenarios"]);
    let mut rows = vec![];
    for criterion in names.iter().filter(|c| public(c)).take(32) {
        let find = |key: &str, field: &str| {
            list(&snap[key])
                .iter()
                .find(|r| fresh && r["criterion"] == *criterion)
                .map(|r| &r[field])
                .filter(|v| public(v))
        };
        rows.push(if let Some(check)=find("matches","check"){json!({"criterion":criterion,"check":check,"observation":"passed","source":"focused"})}else if let Some(observation)=find("lead","observation"){json!({"criterion":criterion,"check":"manual","observation":observation,"source":"lead"})}else{json!({"criterion":criterion,"check":null,"observation":null,"source":"gap"})});
    }
    json!({"change":s["change"],"attempt":attempt,"revision":revision,"rows":rows,"omitted":names.len()-rows.len()})
}
pub(super) fn payload(
    s: &V,
    args: &[String],
    root: &Path,
    revision: &str,
    registry: &V,
) -> Result<V> {
    let h = list(&s["history"]);
    let attempt = attempt(s);
    if args == ["--qa"] {
        return Ok(qa(s, attempt, revision));
    }
    ensure!(
        args.is_empty()
            || args[0] == "--context"
                && args.len() <= 2
                && args.get(1).is_none_or(|k| k.len() == 64
                    && k.bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))),
        "workflow handoff ID [--context [KEY]]"
    );
    let mut out = json!({});
    for key in [
        "change",
        "stage",
        "status",
        "goal",
        "next",
        "documents",
        "workflow",
    ] {
        if let Some(value) = s.get(key) {
            out[key] = value.clone()
        }
    }
    out["revision"] = json!(revision);
    out["attempt"] = json!(attempt);
    let a = &s["adaptive"];
    for key in [
        "agents",
        "gates",
        "planningModel",
        "recommendation",
        "effective",
        "deviations",
    ] {
        let value = if key == "planningModel" {
            if !matches!(s["stage"].as_str(), Some("diagnose" | "design")) {
                continue;
            }
            a["inputs"].get(key)
        } else {
            a.get(key)
        };
        if let Some(v) = value {
            out[key] = v.clone()
        }
    }
    let mut crew = IndexMap::new();
    for row in &h[(attempt + 1) as usize..] {
        crew.insert(
            row["agent"].as_str(),
            json!({"agent":row["agent"],"role":row["role"],"action":row["action"]}),
        );
    }
    out["crew"] = json!(crew.into_values().collect::<Vec<_>>());
    if !args.is_empty() {
        out["context"] = context(s, root, registry, args.get(1))?
    }
    if let Some(last) = h.last()
        && !(s["stage"] == "verify"
            && last["stage"] == s["stage"]
            && matches!(last["action"].as_str(), Some("finish" | "cancel")))
        && let Some(text) = last["result"].as_str()
    {
        out["last"] = json!(String::from_utf16_lossy(
            &text.encode_utf16().take(1800).collect::<Vec<_>>()
        ));
    }
    out["stale"] = json!(s["revision"] != revision);
    Ok(out)
}
pub(super) fn show(
    s: &V,
    args: &[String],
    root: &Path,
    revision: &str,
    registry: &V,
) -> Result<()> {
    println!("{}", payload(s, args, root, revision, registry)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qa_projects_current_matches_lead_observations_and_bounded_gaps() -> Result<()> {
        let revision = "candidate";
        let mut state = json!({
            "stage": "verify", "status": "active", "change": "demo", "history": []
        });
        assert_eq!(qa(&state, attempt(&state), revision)["rows"], json!([]));
        state["scenarios"] = json!((0..40).map(|i| format!("Case {i}")).collect::<Vec<_>>());
        preview(
            &mut state,
            revision,
            &json!([{"name":"Case 1", "test":"[demo] Case 1", "suite":"Web checks",
                "status":"passed", "observation":"private", "result":"APPROVED"}]),
        );
        observe(&mut state, revision, &["Case 0".into(), "Visible".into()])?;
        let previous = state.clone();
        assert!(
            observe(
                &mut state,
                revision,
                &["Case 2".into(), ".work/private".into()]
            )
            .is_err()
        );
        assert_eq!(state, previous);

        let view = qa(&state, attempt(&state), revision);
        assert_eq!(view["omitted"], 8);
        assert_eq!(view["rows"][0]["source"], "lead");
        assert_eq!(view["rows"][1]["source"], "focused");
        assert_eq!(view["rows"][2]["source"], "gap");
        assert!(!view.to_string().contains("private"));
        assert!(!view.to_string().contains("APPROVED"));

        state["history"] = json!([{"action": "back"}]);
        let view = qa(&state, attempt(&state), revision);
        assert!(list(&view["rows"]).iter().all(|row| row["source"] == "gap"));
        Ok(())
    }

    #[test]
    fn omit_sensitive_criteria_and_stale_claims() {
        let state = json!({"change":"test","scenarios":["public","password","/private"],"qa":{"change":"test","attempt":1,"revision":"old","matches":[{"criterion":"public","check":"test"}]}});
        let result = qa(&state, 1, "new");
        assert_eq!(result["omitted"], 2);
        assert_eq!(result["rows"][0]["source"], "gap");
    }
}
