use crate::support::{command, native, observe, put, repo};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}
fn links(path: &Path) {
    let content = read(path);
    let clean = Regex::new(r"(?s)```.*?```|`[^`\n]+`")
        .unwrap()
        .replace_all(&content, "");
    let link = Regex::new(r#"(?:\]\(|\bsrc(?:set)?=")([^")]+)"#).unwrap();
    let headings = Regex::new(r"(?m)^#{1,6} (.+)$").unwrap();
    for entry in link.captures_iter(&clean) {
        let link = &entry[1];
        if link.starts_with("https:") || link.starts_with("http:") {
            continue;
        }
        let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
        let target = if file.is_empty() {
            path.to_path_buf()
        } else {
            path.parent().unwrap().join(file)
        };
        assert!(target.exists(), "{path:?} → {link}");
        if anchor.is_empty() || target.extension().is_none_or(|e| e != "md") {
            continue;
        }
        assert!(
            headings.captures_iter(&read(&target)).any(|c| {
                c[1].to_lowercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '-'))
                    .map(|c| if c == ' ' { '-' } else { c })
                    .collect::<String>()
                    == anchor
            }),
            "{path:?} → {link}"
        );
    }
}

fn walk_docs(root: &Path) {
    for e in fs::read_dir(root).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            // Skill packages have pinned upstream links checked by workflow check.
            if !e.path().ends_with(".agents/skills") {
                walk_docs(&e.path());
            }
        } else if e.path().extension().is_some_and(|ext| ext == "md") {
            links(&e.path());
        }
    }
}

fn run(root: &Path, args: &[&str], code: i32) -> String {
    command(Command::new(native()).current_dir(root).args(args), code)
}

#[test]
fn skills_role_references_and_local_links_survive_generation() {
    let temp = tempfile::tempdir().unwrap();
    let config = repo().join("examples/reading-list.yaml");
    run(
        temp.path(),
        &[
            "generator",
            "create",
            "--config",
            config.to_str().unwrap(),
            "--out",
            "copy",
        ],
        0,
    );
    let product = temp.path().join("copy");
    let sources: Value =
        serde_saphyr::from_str(&read(&repo().join(".agents/skill-sources.yaml"))).unwrap();
    let adapted = sources["skills"].as_object().unwrap();
    let cyrillic = Regex::new(r"\p{Cyrillic}").unwrap();
    for root in [repo(), &product] {
        let skills = root.join(".agents/skills");
        let names = fs::read_dir(&skills)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();
        let mut core = vec![
            "ai", "change", "handoff", "module", "release", "roadmap", "verify",
        ];
        if root == repo() {
            core.extend(["create", "adopt"]);
        }
        for id in core
            .into_iter()
            .map(|name| format!("broccoli-{name}"))
            .chain(adapted.keys().cloned())
        {
            assert!(names.contains(&id), "Missing skill: {id}");
        }
        for name in names {
            let skill = skills.join(&name);
            let source = read(&skill.join("SKILL.md"));
            let prompt = read(&skill.join("agents/openai.yaml"));
            assert!(!cyrillic.is_match(&format!("{source}{prompt}")), "{name}");
            let meta: Value = serde_saphyr::from_str(source.split("---").nth(1).unwrap()).unwrap();
            if let Some(record) = adapted.get(&name) {
                use sha2::{Digest, Sha256};
                assert_eq!(meta["name"], record["parent"], "{name}");
                assert_eq!(
                    record["sha256"],
                    format!("{:x}", Sha256::digest(source.as_bytes()))
                );
                let manifest = read(&skill.join("manifest.json"));
                assert_eq!(
                    record["package"],
                    format!("{:x}", Sha256::digest(manifest.as_bytes()))
                );
                links(&skill.join("BROCCOLI.md"));
            } else {
                assert_eq!(meta["name"], name);
                walk_docs(&skill);
            }
            assert!(!meta["description"].as_str().unwrap().is_empty());
            let ui: Value = serde_saphyr::from_str(&prompt).unwrap();
            if name == "broccoli-better-accessibility" {
                // Upstream ships its own display metadata without a default prompt.
                use sha2::{Digest, Sha256};
                assert_eq!(ui["interface"]["display_name"], "Better Accessibility");
                assert_eq!(
                    format!("{:x}", Sha256::digest(prompt.as_bytes())),
                    "98699206d4fb00b72bcaf69bb446f541644cc0cc3d23967e266731e100a55563"
                );
                continue;
            }
            assert!(
                ui["interface"]["default_prompt"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("${name}"))
            );
        }
        for section in ["docs", ".agents"] {
            walk_docs(&root.join(section));
        }
        for doc in ["README.md", "AGENTS.md", "ROADMAP.md"] {
            links(&root.join(doc));
        }
        run(root, &["workflow", "check"], 0);
    }
    let package: Value = serde_json::from_str(&read(&repo().join("package.json"))).unwrap();
    assert_eq!(
        read(&product.join(".agents/VERSION")).trim(),
        package["version"]
    );
    let profile = observe(
        &product,
        r#"
        import {join} from 'node:path';
        import {loadProfile} from './.agents/scripts/profile.mjs';
        console.log(JSON.stringify(loadProfile(join(process.env.BROCCOLI_FIXTURE_ROOT,'broccoli.yaml')).result.product));
    "#,
        Value::Null,
    );
    assert_eq!(profile, "reading-list");
    for entry in [
        "vendor/skills",
        ".agents/skills/broccoli-create",
        ".agents/skills/broccoli-adopt",
        "target",
        ".agents/dashboard/dist",
        "node_modules",
    ] {
        assert!(!product.join(entry).exists(), "{entry}");
    }
    for file in read(&repo().join("templates/files.txt")).trim().lines() {
        let content = read(&product.join(file));
        assert!(!content.contains("__PRODUCT__"), "{file}");
        assert!(!cyrillic.is_match(&content), "{file}");
    }
}

fn data() -> Value {
    observe(
        repo(),
        r#"
        import {design,observations} from './tests/ui-fixture.mjs';
        console.log(JSON.stringify({design,observations}));
    "#,
        Value::Null,
    )
}

#[test]
fn reject_superficial_ui_evidence() {
    let data = data();
    let design: Value = serde_json::from_str(data["design"].as_str().unwrap()).unwrap();
    for (stage, record) in [("verify", &data["observations"]), ("design", &design)] {
        let inputs: Vec<_> = record
            .as_object()
            .unwrap()
            .keys()
            .map(|key| {
                let mut missing = record.clone();
                missing.as_object_mut().unwrap().remove(key);
                missing
            })
            .collect();
        let results = observe(
            repo(),
            r#"
            import {readFileSync} from 'node:fs';
            import {validateRecord} from './.agents/scripts/ui-review.mjs';
            const {stage,inputs}=JSON.parse(readFileSync(0,'utf8'));
            console.log(JSON.stringify(inputs.map(record=>{
                try {validateRecord(stage,JSON.stringify(record));} catch(e) {return e.message;}
                return null;
            })));
        "#,
            json!({"stage":stage,"inputs":inputs}),
        );
        assert!(
            results.as_array().unwrap().iter().all(Value::is_string),
            "{results}"
        );
    }
}

fn state(root: &Path) -> Value {
    serde_saphyr::from_str(&read(&root.join(".work/demo.yaml"))).unwrap()
}
fn review(root: &Path) -> String {
    observe(
        root,
        r#"
        import {review} from './tests/ui-fixture.mjs';
        console.log(JSON.stringify(review(process.env.BROCCOLI_FIXTURE_ROOT,'demo')));
    "#,
        Value::Null,
    )
    .as_str()
    .unwrap()
    .to_owned()
}

#[test]
fn accept_reviewed_ui() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["generator", "create", "pilot"], 0);
    let root = temp.path().join("pilot");
    let invoke = |args: &[&str], status: i32| {
        let cmd = [&["workflow"][..], args].concat();
        run(&root, &cmd, status)
    };
    put(&root, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
    put(
        &root,
        "package.json",
        r#"{"scripts":{"check:ci":"node title-ci.mjs"}}"#,
    );
    let _ = observe(
        &root,
        r#"
        import {titleFixture} from './tests/title-fixture.mjs';
        titleFixture(process.env.BROCCOLI_FIXTURE_ROOT, 'test("[demo] Both browser captures exist", async () => { const fs = await import("node:fs"); for (const width of ["narrow","wide"]) assert.ok(fs.statSync(".work/ui-review/demo/tasks-success-"+width+".png").size > 0); });');
        console.log('null');
    "#,
        Value::Null,
    );
    invoke(&["start", "demo", "bugfix", "layout", "--scope", "ui"], 0);
    invoke(&["pass", "demo", "diagnosed"], 0);
    assert!(invoke(&["pass", "demo", "plan"], 1).contains("--ds"));
    invoke(&["pass", "demo", "plan", "--ds", " "], 1);
    for (name, body) in [
        (
            "proposal",
            "## Goal\nUsable form\n## Why\nMissing labels\n## Approach\nVisible labels",
        ),
        ("design", "[Proposal](proposal.md)\nUse native controls."),
        (
            "ux",
            "[Proposal](proposal.md) [Design](design.md)\nKeyboard focus.",
        ),
    ] {
        put(&root, &format!("changes/demo/{name}.md"), body);
    }
    invoke(&["pass", "demo", "plan", "--ds", "ok"], 1);
    let data = data();
    let design = data["design"].as_str().unwrap();
    invoke(&["pass", "demo", "plan", "--ds", design], 0);
    assert_eq!(
        state(&root)["history"].as_array().unwrap().last().unwrap()["ds"],
        design
    );
    invoke(&["pass", "demo", "implemented"], 0);
    assert!(invoke(&["verify", "demo", "CI only"], 1).contains("--ds"));
    invoke(
        &[
            "verify",
            "demo",
            "CI",
            "--ds",
            "Playwright passed",
            "--manual",
            "Observed focus",
        ],
        1,
    );
    assert!(
        invoke(
            &[
                "verify",
                "demo",
                "CI",
                "--ds",
                &data["observations"].to_string()
            ],
            1
        )
        .contains("Missing or stale UI browser capture")
    );
    let ds = review(&root);
    let capture = |width: &str| -> PathBuf {
        root.join(format!(".work/ui-review/demo/tasks-initial-{width}.png"))
    };
    let narrow = capture("narrow");
    let wide = capture("wide");
    let original = fs::read(&narrow).unwrap();
    fs::copy(&wide, &narrow).unwrap();
    let wrong = invoke(&["verify", "demo", "CI", "--ds", &ds], 1);
    assert!(
        Regex::new(r"Wrong viewport.*narrow\.png")
            .unwrap()
            .is_match(&wrong),
        "{wrong}"
    );
    fs::write(&narrow, original).unwrap();
    fs::File::open(&narrow)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(60)))
        .unwrap();
    let stale = invoke(&["verify", "demo", "CI", "--ds", &ds], 1);
    assert!(
        Regex::new(r"Recapture stale UI screenshot.*narrow\.png")
            .unwrap()
            .is_match(&stale),
        "{stale}"
    );
    review(&root);
    let report: Value = serde_json::from_str(&ds).unwrap();
    let mut failed = report.clone();
    failed["verdict"] = json!("fail");
    invoke(&["verify", "demo", "CI", "--ds", &failed.to_string()], 1);
    let digest = "0".repeat(64);
    for (key, value) in [
        ("accessibilityAudit", "pass"),
        ("mechanismResult", ""),
        ("webAudit", ""),
        ("actual", ""),
        ("narrow", ""),
        ("recovery", ""),
        ("contrast", ""),
        ("reviewed", digest.as_str()),
    ] {
        let mut invalid = report.clone();
        invalid["surfaces"][0][key] = json!(value);
        invoke(&["verify", "demo", "CI", "--ds", &invalid.to_string()], 1);
    }
    invoke(
        &[
            "verify",
            "demo",
            "CI",
            "--ds",
            &ds,
            "--manual",
            "Fixture control retained focus",
        ],
        0,
    );
    let archive = root.join(".work/reports/demo");
    let state = state(&root);
    let event = state["history"].as_array().unwrap().last().unwrap();
    for shot in event["screenshots"].as_array().unwrap() {
        let file = format!("review-{}.png", shot["sha256"].as_str().unwrap());
        assert!(read(&archive.join("report.md")).contains(&file));
        assert_eq!(
            fs::read(archive.join(file)).unwrap(),
            fs::read(root.join(shot["file"].as_str().unwrap())).unwrap()
        );
    }
    fs::write(wide, "changed").unwrap();
    assert!(invoke(&["pass", "demo", "ship"], 1).contains("wide.png"));
    invoke(&["back", "demo", "design", "scope changed"], 0);
    invoke(&["pass", "demo", "old plan"], 1);
}
