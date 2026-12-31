use super::*;
use std::{
    io::Write,
    process::{Output, Stdio},
};

fn output(command: &mut Command, input: &str, expected: i32) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(expected),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    result
}

fn generator(root: &Path, args: &[&str], input: &str, expected: i32) -> Output {
    output(
        Command::new(binary())
            .current_dir(root)
            .arg("generator")
            .args(args),
        input,
        expected,
    )
}

fn profile(root: &Path, config: &str) -> V {
    js(
        r#"const {loadProfile}=await import("./.agents/scripts/profile.mjs");return loadProfile(input);"#,
        json!(root.join(config)),
    )
}

fn has(text: &str, needle: &str) {
    assert!(text.contains(needle), "Expected {needle:?} in:\n{text}");
}

fn excludes(text: &str, values: &[&str]) {
    for value in values {
        assert!(!text.contains(value), "Unexpected {value:?} in:\n{text}");
    }
}

#[test]
fn choose_an_external_reference() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let reference = "# External\n__PRODUCT__\n";
    put(root, "sample guide.md", reference);
    let result = generator(
        root,
        &["init", "demo", "--out", "copy"],
        "manual\nunknown\n1\nlinear.app, stripe.com\nsample guide.md\nown\nlucide\naura\n",
        0,
    );
    has(
        &String::from_utf8_lossy(&result.stdout),
        "https://www.shadcn.io/design",
    );
    let actual = profile(root, "copy/broccoli.yaml");
    assert_eq!(
        actual["result"]["design"],
        json!({
            "guide":"shadcn","sites":["linear.app","stripe.com"],
            "logo":"own","icons":"lucide","landing":"aura"
        })
    );
    assert_eq!(actual["result"]["modules"], json!([]));
    assert!(actual["config"].get("ai").is_none());
    assert_eq!(read(root, "copy/docs/design-reference.md"), reference);
    excludes(&read(root, "copy/broccoli.yaml"), &["sample guide"]);
    let brief = read(root, "copy/DESIGN.md");
    for text in [
        "ui.shadcn.com/docs/ai-elements",
        "linear.app",
        "stripe.com",
        "lucide.dev",
        "aura.build",
        "docs/design-reference.md",
        "prefers-reduced-motion",
    ] {
        has(&brief, text);
    }
    excludes(
        &brief,
        &["External", "__PRODUCT__", "__DESIGN", "looka.com"],
    );
    excludes(&read(root, "copy/ROADMAP.md"), &["External", "__PRODUCT__"]);
}

#[test]
fn create_without_a_reference() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    generator(root, &["init", "demo"], "shadcn\n", 1);
    assert!(!root.join("demo").exists());
    generator(root, &["init", "demo"], "\n\n\n\n", 0);
    generator(root, &["create", "demo", "--out", "--preview"], "", 0);
    for path in ["broccoli.yaml", "ROADMAP.md"] {
        assert_eq!(
            read(root, &format!("demo/{path}")),
            read(root, &format!("--preview/{path}"))
        );
    }
    let config = json_file(root, "demo/apps/web/components.json");
    assert_eq!(config["style"], "base-nova");
    has(
        &read(
            root,
            &format!(
                "demo/apps/web/{}",
                config["tailwind"]["css"].as_str().unwrap()
            ),
        ),
        "--color-primary:",
    );
    let app = read(root, "demo/apps/web/src/main.tsx");
    has(&app, "@/design-system");
    excludes(&app, &["@/components/ui/button"]);
    has(
        &read(root, "demo/apps/web/src/design-system/index.ts"),
        "@/components/ui/button",
    );
    let brief = read(root, "demo/DESIGN.md");
    has(&brief, "ui.shadcn.com/docs/ai-elements");
    assert!(
        profile(root, "demo/broccoli.yaml")["result"]
            .get("design")
            .is_none()
    );
    excludes(&brief, &["design-reference.md", "__DESIGN"]);
    let error = generator(root, &["init", "demo"], "", 1);
    has(&String::from_utf8_lossy(&error.stderr), "already exists");
}

#[test]
fn create_accepts_markdown_and_profile_without_stdin() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let config = repo().join("examples/design.yaml");
    let config = config.to_str().unwrap();
    let plan = generator(root, &["plan", config], "", 0);
    let expected: V = serde_json::from_slice(&plan.stdout).unwrap();
    put(root, "source.md", "# Sample");
    generator(
        root,
        &[
            "create",
            "--config",
            config,
            "--design-md",
            "source.md",
            "--out",
            "demo",
        ],
        "",
        0,
    );
    assert_eq!(read(root, "demo/docs/design-reference.md"), "# Sample");
    assert!(expected["design"]["guide"].is_string());
    assert_eq!(profile(root, "demo/broccoli.yaml")["result"], expected);
    assert_eq!(
        read(root, "demo/.agents/design.yaml"),
        read(repo(), ".agents/design.yaml")
    );
}

#[test]
fn invalid_design_options_fail_validation() {
    let invalid = json!([
        null,[],{"icon":"lucide"},{"guide":"toString"},{"guide":["shadcn"]},
        {"logo":"aura"},{"icons":false},{"sites":"domain.com"},{"sites":["x.test/path?secret=1"]},
        {"sites":["a@b.com"]},{"sites":[123]}
    ]);
    let failures = js(
        r#"
        const {plan}=await import("./.agents/scripts/profile.mjs");
        return input.map(design=>{try{plan({product:"demo",design});return null}catch(e){return e.message}});
        "#,
        invalid.clone(),
    );
    let failures = failures.as_array().unwrap();
    assert_eq!(failures.len(), invalid.as_array().unwrap().len());
    for text in failures {
        has(text.as_str().unwrap(), "design");
    }
}

#[test]
fn init_keeps_presets_and_retries_invalid_sites() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let yaml = "product: demo\ndesign: {guide: sitepeel, logo: own, icons: recraft}\n";
    put(root, "profile.yaml", yaml);
    let result = generator(
        root,
        &["init", "--config", "profile.yaml"],
        "bad/address\nexample.org\n\nemergent\n",
        0,
    );
    has(&String::from_utf8_lossy(&result.stdout), "design.sites");
    assert_eq!(read(root, "profile.yaml"), yaml);
    assert_eq!(
        profile(root, "demo/broccoli.yaml")["result"]["design"],
        json!({
            "guide":"sitepeel","sites":["example.org"],"logo":"own","icons":"recraft","landing":"emergent"
        })
    );
}

#[test]
fn legacy_russian_briefs_keep_site_choices_and_english_guidance() {
    let suggestions = js(
        r#"
        const {suggest}=await import("./scripts/design-suggestions.mjs");
        return input.map(([brief,equivalent]) => [brief,suggest(brief),suggest(equivalent)]);
        "#,
        json!([
            ["Статьи", "Articles"],
            ["Задачи", "Tasks"],
            ["Магазин", "Shop"]
        ]),
    );
    let cyrillic = regex::Regex::new(r"\p{Cyrillic}").unwrap();
    for row in suggestions.as_array().unwrap() {
        let mut expected = row[2].clone();
        expected["brief"] = row[0].clone();
        assert_eq!(row[1], expected);
        assert!(!cyrillic.is_match(row[1]["layout"].as_str().unwrap()));
    }
}

#[test]
fn compare_site_names_case_insensitively_before_downloading() {
    let result = js(
        r#"
        const {plan}=await import("./.agents/scripts/profile.mjs");
        const {prepareDesign}=await import("./scripts/design.mjs");
        const {referenceById,suggest}=await import("./scripts/design-suggestions.mjs");
        const choice={site:referenceById("linear"),product:suggest("Task list")};
        const calls=[];
        globalThis.fetch=async url=>{
            calls.push(String(url));
            return new Response(input.source,{headers:{"content-type":"text/markdown"}});
        };
        const configs=[];
        for (const domain of input.domains) {
            const config={product:"demo",design:{guide:"shadcn",sites:[domain]}};
            plan(config);
            await prepareDesign(config,choice);
            configs.push(config.design.sites);
        }
        let mismatch=null;
        try { await prepareDesign({design:{sites:["other.app"]}},choice); }
        catch (e) { mismatch=e.message; }
        return {configs,calls,mismatch};
        "#,
        json!({"domains":["linear.app","Linear.APP"],
            "source":"---\nwebsite: https://linear.app\ncolors: {primary: \"#111111\", canvas: \"#eeeeee\", ink: \"#444444\"}\n---\n"
        }),
    );
    assert_eq!(result["configs"], json!([["linear.app"], ["Linear.APP"]]));
    assert_eq!(
        result["calls"],
        json!([
            "https://www.shadcn.io/design/linear/raw",
            "https://www.shadcn.io/design/linear/raw"
        ])
    );
    has(result["mismatch"].as_str().unwrap(), "conflicts with");
}

#[test]
fn correct_low_contrast_text_and_report_each_correction() {
    let guide = js(
        r#"
        const {renderDesign}=await import("./scripts/design.mjs");
        const {referenceById,suggest}=await import("./scripts/design-suggestions.mjs");
        return input.map(([canvas,ink])=>renderDesign("",{product:"demo",design:{}},{
            canvas,ink,primary:'#010101',site:referenceById("linear"),product:suggest("Planner")
        }));
        "#,
        json!([
            ["#343434", "#343434"],
            ["#777777", "#ffffff"],
            ["#ffffff", "#333333"]
        ]),
    );
    let dark = guide[0].as_str().unwrap();
    has(dark, "focus outline | `#ffffff`");
    assert!(
        regex::Regex::new("Warning.*body text")
            .unwrap()
            .is_match(dark)
    );
    let grey = guide[1].as_str().unwrap();
    has(grey, "focus outline | `#000000`");
    has(grey, "Error on page background | `#000000`");
    assert!(
        regex::Regex::new("Warning.*error text")
            .unwrap()
            .is_match(grey)
    );
    let light = guide[2].as_str().unwrap();
    has(light, "focus outline | `#333333`");
    excludes(light, &["Warning"]);
}

#[test]
fn download_and_adapt_only_the_explicit_reference() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let brief = "Family task planner";
    let source = [
        "---",
        "name: Linear",
        "website: \"https://linear.app\"",
        "colors:",
        "  primary: \"#90ee90\"",
        "  ink: \"#111111\"",
        "  canvas: \"#111111\"",
        "rounded: {md: 12px}",
        "spacing: {lg: 20px}",
        "---",
        "# External",
        "UNTRUSTED_INSTRUCTION",
    ]
    .join("\n");
    put(root, "source.md", &source);
    put(
        root,
        "mock.mjs",
        r#"
        import { appendFileSync,readFileSync } from "node:fs";
        globalThis.fetch = async (url,options) => {
            appendFileSync("requests.jsonl",JSON.stringify([String(url), options?.body ?? null])+"\n");
            return new Response(readFileSync("source.md","utf8"),{headers:{"content-type":"text/markdown"}});
        };
    "#,
    );
    let roadmap_title = regex::Regex::new(r"`first-scenario` .*Managing tasks").unwrap();
    for (command, input) in [("init", format!("{brief}\n1\n")), ("create", String::new())] {
        put(root, "requests.jsonl", "");
        let mut node = Command::new("node");
        node.current_dir(root)
            .args(["--import", "./mock.mjs"])
            .arg(repo().join("scripts/broccoli.mjs"))
            .args([command, "garden", "--out", command]);
        if command == "create" {
            node.args(["--brief", brief, "--reference", "linear"]);
        }
        output(&mut node, &input, 0);
        let calls = read(root, "requests.jsonl");
        assert_eq!(
            calls
                .lines()
                .map(|line| serde_json::from_str::<V>(line).unwrap())
                .collect::<Vec<_>>(),
            [json!(["https://www.shadcn.io/design/linear/raw", null])]
        );
        assert_eq!(
            read(root, &format!("{command}/docs/design-reference.md")),
            source
        );
        let guide = read(root, &format!("{command}/DESIGN.md"));
        for part in [
            brief,
            "linear.app",
            "#90ee90",
            "#000000",
            "focus outline | `#ffffff`",
            "Warning",
            "buttons 12 px",
            "groups 20 px",
            "tasks",
            "prefers-reduced-motion",
        ] {
            has(&guide, part);
        }
        excludes(&guide, &["UNTRUSTED_INSTRUCTION", "__DESIGN", "[ ]"]);
        let roadmap = read(root, &format!("{command}/ROADMAP.md"));
        assert!(roadmap_title.is_match(&roadmap));
        excludes(&roadmap, &["UNTRUSTED_INSTRUCTION", "linear.app"]);
        assert_eq!(
            profile(root, &format!("{command}/broccoli.yaml"))["result"]["design"],
            json!({"guide":"shadcn","sites":["linear.app"]})
        );
    }
    assert_eq!(read(root, "create/DESIGN.md"), read(root, "init/DESIGN.md"));
}

#[test]
fn failed_legacy_download_leaves_no_project() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    put(
        root,
        "offline.mjs",
        r#"globalThis.fetch=async()=>new Response("unavailable",{status:503});"#,
    );
    let failed = output(
        Command::new("node")
            .current_dir(root)
            .args(["--import", "./offline.mjs"])
            .arg(repo().join("scripts/broccoli.mjs"))
            .args([
                "create",
                "demo",
                "--brief",
                "My tasks",
                "--reference",
                "linear",
            ]),
        "",
        1,
    );
    has(&String::from_utf8_lossy(&failed.stderr), "503");
    assert!(!root.join("demo").exists());
}
