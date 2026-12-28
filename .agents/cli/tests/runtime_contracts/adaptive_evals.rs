use crate::support::{command, observe, put, repo};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
const SOL: &str = "gpt-6.2-sol";
const ASTRA: &str = "gpt-6.3-astra";
const CASES: [(&str, &str, &str, &[&str]); 3] = [
    ("lookup", "solo", "low", &["behavior"]),
    ("medium", "auto", "medium", &["behavior"]),
    (
        "complex",
        "team",
        "high",
        &["behavior", "concurrency", "reviewer"],
    ),
];

fn fixture() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    for path in [".agents/workflows", ".agents/stages", ".codex/agents"] {
        let link = temp.path().join(path);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        command(
            Command::new("cp")
                .arg("-R")
                .arg(repo().join(path))
                .arg(link),
            0,
        );
    }
    let project = observe(
        repo(),
        r#"
        import { library, smoke } from './tests/pilot/inputs.mjs';
        console.log(JSON.stringify({library,smoke}));
    "#,
        Value::Null,
    );
    for (file, key) in [
        ("library.mjs", "library"),
        ("tests/smoke.test.mjs", "smoke"),
    ] {
        put(temp.path(), file, project[key].as_str().unwrap());
    }
    temp
}

fn plans(root: &Path, input: &[Value]) -> Vec<Value> {
    observe(
        root,
        r#"
        import { readFileSync } from 'node:fs';
        import { plan } from './.agents/scripts/plan.mjs';
        import { trials } from './tests/pilot/inputs.mjs';
        import { scale } from './tests/pilot/scale.mjs';
        const root=process.env.BROCCOLI_FIXTURE_ROOT;
        const scenarios={
            lookup:[trials.lookup,['library.mjs']],
            medium:[scale.medium,['library.mjs','tests/import.test.mjs']],
            complex:[scale.complex,['library.mjs','tests/store.test.mjs']],
        };
        const inputs=JSON.parse(readFileSync(0,'utf8'));
        console.log(JSON.stringify(inputs.map(({id,...options})=>{
            const [{request:goal,route},files]=scenarios[id];
            return plan({root,id,goal,route,files,...options});
        })));
    "#,
        json!(input),
    )
    .as_array()
    .unwrap()
    .clone()
}
fn has(values: &Value, needle: &str) -> bool {
    values
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == needle)
}
fn gates(result: &Value) -> Vec<&str> {
    let mut values: Vec<_> = result["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g.as_str().unwrap())
        .collect();
    values.sort_unstable();
    values
}

#[test]
fn compare_pilot_decisions_across_modes_and_slot_limits() {
    let temp = fixture();
    for (id, mode, risk, expected) in CASES {
        let cases: Vec<_> = [1, 3]
            .into_iter()
            .flat_map(|slots| {
                [None, Some("solo"), Some("auto"), Some("team")]
                    .into_iter()
                    .map(move |explicit| (slots, explicit))
            })
            .collect();
        let input: Vec<_> = cases
            .iter()
            .map(|(slots, explicit)| {
                let mut input = json!({"id":id,"models":[SOL,ASTRA],"maxAgents":slots});
                if let Some(explicit) = explicit {
                    input["mode"] = json!(explicit);
                }
                input
            })
            .collect();
        for ((slots, explicit), result) in cases.into_iter().zip(plans(temp.path(), &input)) {
            let label = format!("{id}, {explicit:?}, {slots} slots");
            assert_eq!(
                result["mode"],
                explicit.unwrap_or(if slots == 1 { "solo" } else { mode }),
                "{label}"
            );
            assert_eq!(result["risk"], risk, "{label}");
            assert_eq!(gates(&result), expected, "{label}");
            assert_eq!(
                result["stages"][0] == "implement",
                id == "lookup" && result["mode"] == "solo",
                "{label}"
            );
            assert_eq!(
                has(&result["blockers"], "Team needs a specialist slot."),
                slots == 1 && explicit == Some("team"),
                "{label}"
            );
            if risk == "high" {
                assert!(
                    result["agents"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|a| a["role"] == "reviewer" && a["stage"] == "verify"),
                    "{label}"
                );
                assert_eq!(
                    has(
                        &result["reasons"],
                        "Arrange independent external review before verification."
                    ),
                    slots == 1 || result["mode"] == "solo",
                    "{label}"
                );
            }
        }
    }
}

#[test]
fn keep_pilot_gates_when_routing_to_available_models() {
    let temp = fixture();
    for (id, _, _, expected) in CASES {
        let results = plans(
            temp.path(),
            &[
                json!({"id":id,"mode":"solo","models":[SOL,ASTRA]}),
                json!({"id":id,"mode":"solo","models":[SOL]}),
                json!({"id":id,"mode":"solo","models":[SOL,ASTRA],"model":SOL,"effort":"low"}),
                json!({"id":id,"mode":"solo","models":[SOL],"model":ASTRA,"effort":"low"}),
            ],
        );
        assert_eq!(
            results[0]["agents"][0]["model"],
            if id == "complex" { ASTRA } else { SOL }
        );
        assert!(
            results[1]["agents"]
                .as_array()
                .unwrap()
                .iter()
                .all(|a| a["model"] == SOL)
        );
        if id == "complex" {
            assert!(
                results[1]["reasons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r.as_str().unwrap().contains("confirm"))
            );
        }
        assert!(
            results[2]["agents"]
                .as_array()
                .unwrap()
                .iter()
                .all(|a| a["model"] == SOL && a["effort"] == "low")
        );
        assert!(has(&results[3]["blockers"], "Requested model unavailable."));
        for result in &results[1..] {
            assert_eq!(gates(result), expected);
        }
    }
}
