use crate::{
    mode_evals::eval,
    support::{git, observe, put},
};
use serde_json::{Value, json};
use std::path::Path;

fn evidence(root: &Path, args: Value) -> Value {
    observe(
        root,
        r#"
        import {readFileSync} from 'node:fs';
        import {loadCriteria,observations} from './scripts/mode-evidence.mjs';
        const {action,criteriaFile,trial,criteria,check,task,probe}=JSON.parse(readFileSync(0,'utf8'));
        const root=process.env.BROCCOLI_FIXTURE_ROOT;
        try {
            const result=action==='load'?loadCriteria(criteriaFile,trial):await observations(criteria,check,{task,root,probe:probe??undefined});
            console.log(JSON.stringify(result));
        } catch(e) {console.log(JSON.stringify({error:e.message}));}
    "#,
        args,
    )
}

fn rejects(row: Value) {
    assert!(
        row["error"]
            .as_str()
            .unwrap_or("")
            .contains("Invalid trusted"),
        "{row}"
    );
}

#[test]
fn live_mode_evaluation_uses_trusted_checks_and_preserves_existing_fingerprints() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("candidate");
    put(&root, "candidate.txt", "candidate");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "candidate.txt"]);
    git(&root, &["commit", "-qm", "candidate"]);

    let trial = json!({"task":"example","grader":"a".repeat(64),"input":"existing input","prompt":"existing prompt",
        "mode":"solo","model":"model","effort":"low","status":"done"});
    let historical = trial.clone();
    let fact = json!({"criterion":"Checked","check":"Trusted check","observation":"Observed fact","source":"check.mjs"});
    let gap = json!({"criterion":"Uncovered","check":"No result","observation":null,"source":"check.mjs"});
    let mapping =
        json!({"grader":trial["grader"],"tasks":{"example":{"passed":1,"rows":[fact,gap]}}});
    let path = dir.path().join("criteria.json");
    let save = |v: &Value| put(dir.path(), "criteria.json", &v.to_string());
    let load = |v: &Value| {
        evidence(
            &root,
            json!({"action":"load","criteriaFile":path,"trial":v}),
        )
    };
    save(&mapping);
    let criteria = load(&trial);
    assert!(criteria.get("error").is_none(), "{criteria}");
    for (key, value) in [("grader", json!("b".repeat(64))), ("task", json!("other"))] {
        let mut changed = trial.clone();
        changed[key] = value;
        rejects(load(&changed));
    }
    let mut duplicate = mapping.clone();
    duplicate["tasks"]["example"]["rows"] = json!([fact, fact]);
    save(&duplicate);
    rejects(load(&trial));
    let mut oversized = fact.clone();
    oversized["observation"] = json!("x".repeat(1001));
    duplicate["tasks"]["example"]["rows"] = json!([oversized]);
    save(&duplicate);
    rejects(load(&trial));

    let check =
        json!({"status":0,"ok":true,"passed":1,"failed":0,"summary":"Agent says Uncovered passed"});
    let run = |check: &Value, task: &str, probe: Option<&Path>| {
        evidence(
            &root,
            json!({
                "action":"observations","criteria":criteria,"check":check,"task":task,"probe":probe,
            }),
        )
    };
    assert_eq!(run(&check, "example", None), json!([fact, gap]));
    for (key, value) in [
        ("status", json!(1)),
        ("ok", json!(false)),
        ("passed", json!(2)),
        ("failed", json!(1)),
    ] {
        let mut failed = check.clone();
        failed[key] = value;
        rejects(run(&failed, "example", None));
    }
    rejects(run(&check, "other", None));
    let probe = |name: &str, body: &str, inside: bool| {
        let folder = if inside { &root } else { dir.path() };
        let file = format!("{name}.mjs");
        put(
            folder,
            &file,
            &format!("export async function probe(task, root) {{ {body} }}"),
        );
        run(&check, "example", Some(&folder.join(file)))
    };
    let supplemental = json!({"criterion":"Uncovered","check":"Independent supplemental check","observation":"Observed","source":"probe.mjs"});
    let mut approved = supplemental.clone();
    approved["source"] = json!("Supplemental probe · probe.mjs");
    assert_eq!(
        probe("gap", &format!("return {};", json!([supplemental])), false),
        json!([fact, approved])
    );
    assert_eq!(
        probe("worker-failed", "throw Error('worker failed');", false),
        json!([fact, gap])
    );
    assert_eq!(
        probe("unresolved", &format!("return {};", json!([gap])), false),
        json!([fact, gap])
    );
    rejects(probe(
        "overwrite",
        &format!("return {};", json!([fact])),
        false,
    ));
    let mut unknown = gap;
    unknown["criterion"] = json!("Unknown");
    rejects(probe(
        "unknown",
        &format!("return {};", json!([unknown])),
        false,
    ));
    rejects(probe("candidate-owned", "return [];", true));
    rejects(probe(
        "mutating",
        r#"
        const {writeFileSync}=await import('node:fs');
        writeFileSync(root+'/candidate.txt','changed');
        return [];
    "#,
        false,
    ));
    assert_eq!(trial, historical);
    let rows = ["solo", "auto", "team"].map(|mode| {
        let mut row = historical.clone();
        row["mode"] = json!(mode);
        row
    });
    let report = eval("report", json!([rows]));
    assert!(
        report["attempts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|attempt| {
                attempt["comparable"] == true
                    && attempt["grader"] == historical["grader"]
                    && attempt["input"] == historical["input"]
                    && attempt["prompt"] == historical["prompt"]
            })
    );
}
