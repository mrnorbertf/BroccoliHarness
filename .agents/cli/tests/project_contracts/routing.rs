use super::*;
use std::collections::BTreeSet;

fn upstream(role: bool, mode: &str) -> V {
    let pin = "a".repeat(40);
    let head = "b".repeat(40);
    let dir = "c".repeat(40);
    let old = "d".repeat(40);
    let next = "e".repeat(40);
    let mut items = json!({});
    let entries = if role {
        for (id, path) in [
            ("shared", "role.md"),
            ("same", "stable.toml"),
            ("gone", "old.md"),
            ("replaced", "replaced.md"),
        ] {
            items[id] = json!({"repo":"team/example","path":format!("agents/{path}"),"roles":if id=="same"{json!(["lead"])}else{json!(["reviewer","contract"])},"commit":pin,"blob":old});
        }
        json!([{"type":"blob","path":"role.md","sha":match mode{"invalid"=>"?","license"=>&old,_=>&next}},{"type":"blob","path":"stable.toml","sha":old},{"type":"tree","path":"replaced.md","sha":dir}])
    } else {
        for (id, path) in [("one", "one"), ("two", "two"), ("removed", "deleted")] {
            items[id] = json!({"repo":"org/example","path":format!("skills/{path}"),"tree":old,"commit":pin});
        }
        json!([{"type":"tree","path":"one","sha":old},{"type":"tree","path":"two","sha":next}])
    };
    let result = js(
        r#"const {updates,printUpdates}=await import('./.agents/scripts/'+(input.role?'upstream':'skill-updates')+'.mjs');
 const {items,head,dir,pin,mode,entries,role}=input;
 const calls=[];
 const report=await updates(items,async path=>{
 calls.push(path);
 if(mode==='offline')throw Error('offline');
 if(path.endsWith("commits/HEAD"))return {sha:head};
 if(path.endsWith(dir))return {tree:entries,truncated:mode==='truncated'};
 return {tree:[{path:role?'agents':'skills',type:'tree',sha:dir},{path:role?'LICENSE':'LICENSE-CONTENT',type:'blob',sha:mode==='license'&&path.endsWith(head)?head:pin}]}
 });
 const print=(data,json)=>{const lines=[];const status=printUpdates(data,json,(...s)=>lines.push(s.join(' ')));return {lines,status}};
 const outputs=role&&mode==='normal'?[print(report.slice(0,1),false),print(report.slice(0,1),true),...['current','missing','error'].map(status=>print([{status}],true))]:[];
 return {report,items,calls,outputs}"#,
        json!({"items":items,"head":head,"dir":dir,"pin":pin,"entries":entries,"role":role,"mode":mode}),
    );
    assert_eq!(result["items"], items);
    result
}
#[test]
fn upstream_role_reports_distinguish_replacements_license_errors_and_missing_files() {
    let result = upstream(true, "normal");
    let rows = &result["report"];
    assert_eq!(result["calls"].as_array().unwrap().len(), 4);
    for (i, s) in ["changed", "current", "missing", "missing"]
        .iter()
        .enumerate()
    {
        assert_eq!(rows[i]["status"], *s)
    }
    assert_eq!(rows[0]["roles"], json!(["reviewer", "contract"]));
    assert_eq!(rows[0]["blob"], "e".repeat(40));
    assert_eq!(rows[1]["blob"], "d".repeat(40));
    assert_eq!(rows[2].get("blob"), Some(&V::Null));
    let out = &result["outputs"];
    for (i, n) in [2, 2, 0, 2, 1].iter().enumerate() {
        assert_eq!(out[i]["status"], *n)
    }
    let lines = &out[0]["lines"];
    assert!(
        regex::Regex::new("reviewer, contract.*shared")
            .unwrap()
            .is_match(lines[0].as_str().unwrap())
    );
    assert!(lines[1].as_str().unwrap().contains(&format!(
        "https://github.com/team/example/compare/{}...{}",
        "a".repeat(40),
        "b".repeat(40)
    )));
    assert!(lines[2].as_str().unwrap().contains(&"e".repeat(40)));
    assert_eq!(
        serde_json::from_str::<V>(out[1]["lines"][0].as_str().unwrap()).unwrap(),
        json!([rows[0]])
    );
    let changed = upstream(true, "license");
    let row = &changed["report"][0];
    assert_eq!(row["blob"], "d".repeat(40));
    assert_eq!(row["licenseChanged"], true);
    assert_eq!(row["status"], "changed");
    for mode in ["offline", "invalid", "truncated"] {
        let r = upstream(true, mode);
        let row = &r["report"][0];
        assert_eq!(row["status"], "error");
        assert_eq!(row["roles"], rows[0]["roles"]);
        assert!(!row["message"].as_str().unwrap().is_empty());
    }
}
#[test]
fn skill_updates_cache_api_reads_and_reject_incomplete_metadata() {
    let result = upstream(false, "normal");
    assert_eq!(result["calls"].as_array().unwrap().len(), 4);
    for (i, s) in ["current", "changed", "missing"].iter().enumerate() {
        assert_eq!(result["report"][i]["status"], *s)
    }
    let changed = upstream(false, "license");
    assert_eq!(changed["report"][0]["licenseChanged"], true);
    assert_eq!(changed["report"][0]["status"], "changed");
    for mode in ["offline", "truncated"] {
        assert_eq!(upstream(false, mode)["report"][0]["status"], "error");
    }
    for (sha, present, status) in [
        (Some("c"), true, "current"),
        (Some("d"), true, "changed"),
        (Some("c"), false, "missing"),
        (None, true, "error"),
    ] {
        let row = js(
            r#"const {updates}=await import('./.agents/scripts/skill-updates.mjs');
 const pin='a'.repeat(40),head='b'.repeat(40),tree='c'.repeat(40);
 const [row]=await updates({demo:{repo:'org/demo',path:'.',commit:pin,tree}},async path=>{
 if(path.endsWith('/commits/HEAD'))return {sha:head,commit:{tree:{sha:input.sha??undefined}}};
 if(![pin,head].some(id=>path.endsWith('/git/trees/'+id)))throw Error(path);
 return {tree:input.present?[{path:'SKILL.md',type:'blob'}]:[]}
 });return row"#,
            json!({"sha":sha.map(|s|s.repeat(40)),"present":present}),
        );
        assert_eq!(row["status"], status);
        if status == "changed" {
            assert_eq!(row["tree"], "d".repeat(40))
        }
    }
}
#[test]
fn reviewed_snapshots_are_pinned_and_routed() {
    let mut names = BTreeSet::new();
    let pattern = regex::Regex::new("skills/(broccoli-[a-z-]+)/SKILL.md").unwrap();
    for stage in ["design", "implement", "verify", "collect"] {
        let out = run(
            repo(),
            &[
                "workflow",
                "skills",
                stage,
                "api,web,ui,async,vite,e2e,creative,landing,visualize,native,search,analogs",
            ],
            0,
        );
        for m in pattern.captures_iter(&out) {
            names.insert(m[1].to_owned());
        }
    }
    let skills = js(
        "return (await import('./.agents/scripts/skills.mjs')).skills",
        V::Null,
    );
    let skills = skills.as_object().unwrap();
    assert_eq!(names, skills.keys().cloned().collect());
    let catalog = read(repo(), "docs/skills.md");
    let pilot = read(repo(), "docs/skills-github.md");
    for item in skills.values() {
        let field = |k: &str| item[k].as_str().unwrap();
        let link = format!("[{}](", field("parent"));
        assert!(catalog.contains(&format!(
            "{link}https://github.com/{}/blob/{}/",
            field("repo"),
            field("commit")
        )));
        if !["creative", "landing", "visualize", "search", "analogs"]
            .iter()
            .any(|s| item["scopes"].as_array().unwrap().contains(&json!(s)))
        {
            assert!(pilot.split("## Sources").next().unwrap().contains(&link));
        }
    }
}
mod design_routing {
    use super::*;
    #[test]
    fn apply_routed_skills() {
        let (_t, r) = project();
        std::os::unix::fs::symlink(repo().join("node_modules"), r.join("node_modules")).unwrap();
        for (stage, role, methods) in [
            (
                "requirements",
                "analyst",
                "ui-ux-pro-max bencium-ux-designer visualize",
            ),
            (
                "design",
                "architect",
                "frontend-design ui-ux-pro-max bencium-ux-designer visualize accesslint web-design-guidelines",
            ),
            (
                "implement",
                "implementer",
                "frontend-design visualize bencium-ux-designer",
            ),
            ("verify", "qa", "web-design-guidelines accesslint visualize"),
        ] {
            let card = js(
                r#"const {cwd,stage,role}=input;const {buildCard}=await import(cwd+'/.agents/scripts/cards.mjs');
 const state={change:'pilot',stage,goal:'Edit a task',scope:['ui'],adaptive:{skills:[]}};
 return buildCard({cwd,state,role,handoff:{...state,status:'active',attempt:1,revision:'base'}})"#,
                json!({"cwd":r,"stage":stage,"role":role}),
            );
            for method in methods.split_whitespace() {
                let file = format!(".agents/skills/broccoli-{method}/SKILL.md");
                assert_eq!(
                    card["skills"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|name| **name == file)
                        .count(),
                    1
                );
                use sha2::{Digest, Sha256};
                let inputs = card["skillInputs"].as_array().unwrap();
                let pos = inputs
                    .iter()
                    .position(|input| input["path"] == file)
                    .unwrap();
                let integration = file.replace("SKILL.md", "BROCCOLI.md");
                assert_eq!(inputs[pos - 1]["path"], integration);
                for (input, path) in [(&inputs[pos], &file), (&inputs[pos - 1], &integration)] {
                    let bytes = fs::read(r.join(path)).unwrap();
                    assert_eq!(input["digest"], format!("{:x}", Sha256::digest(bytes)));
                }
                assert!(
                    card["instructions"]
                        .to_string()
                        .contains("Read every skillInputs file in full")
                );
            }
            assert!(!card["skills"].to_string().contains("react-native-skills"));
            assert!(serde_json::to_vec(&card).unwrap().len() <= 65_536);
        }
        for goal in ["React Native screen", "Expo navigation", "export API"] {
            let raw = run(&r, &["plan", goal], 0);
            let plan: V = serde_json::from_str(&raw).unwrap();
            let scope = plan["scopes"].as_array().unwrap();
            assert_eq!(scope.contains(&json!("native")), goal != "export API");
            if goal == "export API" {
                assert!(!raw.contains("broccoli-visualize"))
            } else {
                assert!(scope.contains(&json!("ui")));
                assert!(raw.contains("broccoli-react-native-skills"));
                assert!(!raw.contains("broccoli-web-design-guidelines"))
            }
        }
        for file in [
            "apps/mobile/src/api.ts",
            "android/src/Client.kt",
            "ios/Transport.swift",
        ] {
            let plan: V =
                serde_json::from_str(&run(&r, &["plan", "Update API client", "--files", file], 0))
                    .unwrap();
            let scopes = plan["scopes"].as_array().unwrap();
            assert!(scopes.contains(&json!("api")));
            assert!(!scopes.contains(&json!("native")) && !scopes.contains(&json!("ui")));
        }
        let design = ui_design();
        let mut data: V = serde_json::from_str(&design).unwrap();
        let validate = |v: &V| {
            js(
                "const {validateRecord}=await import(input.cwd+'/.agents/scripts/ui-review.mjs');try{return validateRecord('design',JSON.stringify(input.data),['ui','native'])[0].platform}catch(e){return e.message}",
                json!({"cwd":r,"data":v}),
            )
        };
        assert!(validate(&data).as_str().unwrap().contains("native"));
        data["surfaces"][0]["platform"] = json!("native");
        data["surfaces"][0]["nativePlan"] = json!("Test Android back navigation and font scaling");
        assert_eq!(validate(&data), "native");
        let result = run(&r, &["workflow", "skills", "verify", "native"], 0);
        assert!(
            result.contains("react-native-skills") && !result.contains("web-design-guidelines")
        );
        checked(
            Command::new("cp").current_dir(&r).args([
                "-R",
                "changes/project-health",
                "changes/routed",
            ]),
            0,
        );
        run(
            &r,
            &[
                "workflow",
                "start",
                "routed",
                "feature",
                "Edit a task",
                "--scope",
                "ui",
            ],
            0,
        );
        for text in ["intent", "criteria"] {
            run(&r, &["workflow", "pass", "routed", text], 0);
        }
        for k in ["direction", "rationale", "journey", "mechanism"] {
            let mut ds: V = serde_json::from_str(&design).unwrap();
            let mut second = ds["surfaces"][0].clone();
            second["id"] = json!("second");
            second[k] = json!("done");
            ds["surfaces"].as_array_mut().unwrap().push(second);
            let out = run(
                &r,
                &[
                    "workflow",
                    "pass",
                    "routed",
                    "decision",
                    "--ds",
                    &ds.to_string(),
                ],
                1,
            );
            assert!(
                out.contains(&format!("second skill evidence: {k}")),
                "{out}"
            );
        }
        run(
            &r,
            &["workflow", "pass", "routed", "decision", "--ds", &design],
            0,
        );
    }
}
