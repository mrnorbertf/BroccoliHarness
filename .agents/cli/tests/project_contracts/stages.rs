use super::*;
use std::io::Write;

fn fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let (temp, root) = project();
    git(&root, &["init", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "fixture"]);
    (temp, root)
}

fn runtime(root: &Path, args: &[&str], responses: V) -> V {
    js(
        r#"
        const { runtime } = await import("./.agents/scripts/stage-runtime.mjs");
        const fs = await import("node:fs");
        const path = await import("node:path");
        process.chdir(input.root);
        const seen = [];
        let error = null;
        try {
            await runtime(input.args, async ({packet,cwd,write}) => {
                seen.push({packet, write});
                const response = (packet.probe ? input.responses.probe : undefined) ?? input.responses[packet.stage] ?? input.responses.default;
                if (response?.error) throw new Error(response.error);
                if (response?.copy) {
                    const [source, target] = response.copy;
                    fs.cpSync(path.join(cwd, source), path.join(cwd, target), {recursive:true});
                }
                for (const [file, body] of Object.entries(response?.write ?? {})) {
                    fs.writeFileSync(path.join(cwd, file), body);
                }
                return {status:response?.status ?? "ready",summary:"Reviewed goal",
                    artifacts:Object.keys(response?.write ?? {}),evidence:["fixture"]};
            });
        } catch (e) {
            error = e.message;
        }
        return {seen,error};
        "#,
        json!({"root":root,"args":args,"responses":responses}),
    )
}

fn seen(result: &V) -> &[V] {
    result["seen"].as_array().unwrap().as_slice()
}

fn expect_error(result: &V, word: &str) {
    assert!(
        result["error"]
            .as_str()
            .is_some_and(|text| text.contains(word)),
        "{result}"
    );
}

#[test]
fn reconstruct_the_next_stage() {
    let (_temp, root) = fixture();
    let result = runtime(
        &root,
        &[
            "run",
            "homepage",
            "Build the homepage",
            "--strategy",
            "double",
            "--probes",
            "2",
        ],
        json!({
            "discovery":{
                "copy":["changes/project-health","changes/homepage"],
                "write":{"brief.md":"Keyboard support"},
            },
            "default":{"status":"demo"},
            "requirements":{"status":"ready"},
            "probe":{"status":"ready"},
            "design":{"status":"demo"},
        }),
    );
    let events = seen(&result);
    let stages: Vec<_> = events
        .iter()
        .map(|event| event["packet"]["stage"].as_str().unwrap())
        .collect();
    assert_eq!(
        stages,
        [
            "discovery",
            "requirements",
            "requirements",
            "requirements",
            "design",
            "design",
            "design"
        ],
        "Runtime result: {result}"
    );
    for event in events {
        let packet = &event["packet"];
        assert!(serde_json::to_vec(packet).unwrap().len() <= 65_536);
        if let Some(skills) = packet["skills"].as_array() {
            let inputs = packet["skillInputs"].as_array().unwrap();
            assert!(skills.iter().all(|path| inputs.iter().any(|input| {
                input["path"] == *path && input["digest"].as_str().is_some_and(|s| s.len() == 64)
            })));
        }
        let stage = packet["stage"].as_str().unwrap();
        let probe = packet
            .get("probe")
            .is_some_and(|value| !value.is_null() && *value != false);
        assert_eq!(event["write"], stage == "discovery");
        if !probe {
            assert_eq!(
                packet["sandbox"],
                if stage == "discovery" {
                    "workspace-write"
                } else {
                    "read-only"
                }
            );
        }
        if stage != "discovery" {
            assert_eq!(packet["artifacts"][0]["path"], "brief.md");
            assert_eq!(packet["goal"], "Build the homepage");
            if stage == "design" {
                assert_eq!(
                    packet["graph"]["path"],
                    "graphify-out/changes/homepage/graph.json"
                );
            }
            if probe {
                assert_eq!(event["write"], false);
            } else {
                assert_eq!(packet["alternatives"].as_array().unwrap().len(), 2);
            }
        }
    }
    assert_eq!(state(&root, "homepage")["status"], "blocked");
    let feedback = runtime(
        &root,
        &["card", "homepage", "--feedback", "continue"],
        V::Null,
    );
    expect_error(&feedback, "only a task ID");
    let after = state(&root, "homepage");
    assert_eq!(after["status"], "blocked");
    assert!(
        after["roles"]
            .as_array()
            .unwrap()
            .contains(&json!("reviewer"))
    );
}

#[test]
fn reject_stale_work() {
    let (_temp, root) = fixture();
    let first = runtime(
        &root,
        &["run", "fix", "Fix typo in README", "--budget", "1"],
        json!({
            "default":{"write":{"brief.md":"one"}},
        }),
    );
    expect_error(&first, "budget");
    let file = root.join(".work/trees/fix/brief.md");
    fs::OpenOptions::new()
        .append(true)
        .open(file)
        .unwrap()
        .write_all(b"two")
        .unwrap();
    let retry = runtime(&root, &["run", "fix"], V::Null);
    expect_error(&retry, "Stale");
    assert!(seen(&retry).is_empty());
}

#[test]
fn stop_uncertain_dispatch() {
    let (_temp, root) = fixture();
    let first = runtime(
        &root,
        &["run", "retry", "Fix typo in README"],
        json!({
            "default":{"error":"transport"},
        }),
    );
    expect_error(&first, "transport");
    let retry = runtime(&root, &["run", "retry"], V::Null);
    expect_error(&retry, "Uncertain dispatch");
    assert!(seen(&retry).is_empty());
}

#[test]
fn respect_a_stricter_implementation_role() {
    let (_temp, root) = fixture();
    let role = root.join(".codex/agents/implementer.toml");
    fs::OpenOptions::new()
        .append(true)
        .open(role)
        .unwrap()
        .write_all(b"\nsandbox_mode = \"read-only\"\n")
        .unwrap();
    let result = runtime(
        &root,
        &["run", "restrict", "Fix typo in README"],
        json!({"default":{"status":"blocked"}}),
    );
    let events = seen(&result);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["packet"]["stage"], "implement");
    assert_eq!(events[0]["packet"]["sandbox"], "read-only");
    assert_eq!(events[0]["write"], false);
}

#[test]
fn dispatch_a_project_stage() {
    let (_temp, root) = fixture();
    put(
        &root,
        ".broccoli/config.yaml",
        "version: 1\nscopes: [media]\nknowledge: [knowledge/project.md]\n",
    );
    let commands = [
        "add role editor",
        "add stage mediareview --owner editor",
        "add skill film-timeline --scope media --stages mediareview",
        "add workflow media-feature --scope media --insert mediareview --after design",
        "inspect workflow media-feature",
        "validate",
    ];
    let extension = js(
        r#"const {extensionCLI}=await import("./.agents/scripts/extension-cli.mjs");
        process.chdir(input.root);
        for (const args of input.commands) extensionCLI(args.split(" "));
        try { extensionCLI(["add","role"]); return null; } catch (e) { return e.message; }"#,
        json!({"root":root,"commands":commands}),
    );
    assert!(extension.is_string());
    git(&root, &["add", ".broccoli"]);
    git(&root, &["commit", "-m", "extensions"]);
    let result = runtime(
        &root,
        &[
            "run",
            "timeline",
            "Build a title",
            "--scope",
            "media",
            "--strategy",
            "double",
        ],
        json!({"mediareview":{"status":"demo"}}),
    );
    let events = seen(&result);
    let stages: Vec<_> = events
        .iter()
        .map(|event| event["packet"]["stage"].as_str().unwrap())
        .collect();
    assert_eq!(
        stages,
        ["discovery", "requirements", "design", "mediareview"]
    );
    let media = &events[3]["packet"];
    assert_eq!(events[3]["write"], false);
    assert_eq!(media["workflow"], "media-feature");
    assert_eq!(media["roleGuide"], ".broccoli/roles/editor.toml");
    assert!(
        media["skills"]
            .as_array()
            .unwrap()
            .contains(&json!(".broccoli/skills/film-timeline/SKILL.md"))
    );
    assert_eq!(
        media["knowledge"],
        json!([".broccoli/knowledge/project.md"])
    );
}

mod async_state_review {
    use super::*;

    #[test]
    fn generated_review_requires_current_state_and_access() {
        let (_temp, root) = project();
        let reviewer = read(&root, ".codex/agents/reviewer.toml");
        let verify = read(&root, ".agents/stages/verify/CONTEXT.md");
        for (path, guide) in [("reviewer.toml", &reviewer), ("verify/CONTEXT.md", &verify)] {
            for instruction in ["after each wait", "before applying"] {
                assert!(
                    guide.contains(instruction),
                    "{path} is missing {instruction:?}"
                );
            }
        }
        let guidance = format!("{reviewer}\n{verify}");
        for example in ["stale settings", "revoked access", "passing control"] {
            assert!(
                guidance.contains(example),
                "Generated guidance is missing {example:?}"
            );
        }
    }

    #[test]
    fn detect_stale_settings() {
        let observed = js(
            r#"
            async function run(checkFreshness) {
                const first = Promise.withResolvers();
                const second = Promise.withResolvers();
                let latestRead = 0;
                const displayed = [];
                async function readSettings(response) {
                    const read = ++latestRead;
                    const settings = await response;
                    if (!checkFreshness || read === latestRead) displayed.push(settings);
                }

                const olderRead = readSettings(first.promise);
                const newerRead = readSettings(second.promise);
                second.resolve("B");
                await newerRead;
                first.resolve("A");
                await olderRead;
                return displayed;
            }
            return {unguarded: await run(false), guarded: await run(true)};
            "#,
            V::Null,
        );
        assert_eq!(observed, json!({"unguarded":["B","A"],"guarded":["B"]}));
    }

    fn protected_effect(revoke: bool, check_access: bool) -> V {
        js(
            r#"
            const actor = "editor";
            const resource = "settings";
            const grant = actor + ":" + resource;
            const permissions = new Set([grant]);
            const response = Promise.withResolvers();
            const effects = [];
            async function applySettings() {
                if (!permissions.has(grant)) return "denied";
                const setting = await response.promise;
                if (input.checkAccess && !permissions.has(grant)) return "denied";
                effects.push({actor, resource, setting});
                return "applied";
            }

            const inFlight = applySettings();
            if (input.revoke) permissions.delete(grant);
            response.resolve("B");
            return {outcome: await inFlight, effects};
            "#,
            json!({"revoke":revoke,"checkAccess":check_access}),
        )
    }

    #[test]
    fn detect_revoked_access() {
        assert_eq!(
            protected_effect(true, false),
            json!({"outcome":"applied","effects":[{"actor":"editor","resource":"settings","setting":"B"}]}),
        );
        assert_eq!(
            protected_effect(true, true),
            json!({"outcome":"denied","effects":[]}),
        );
    }

    #[test]
    fn accept_current_results() {
        assert_eq!(
            protected_effect(false, true),
            json!({"outcome":"applied","effects":[{"actor":"editor","resource":"settings","setting":"B"}]}),
        );
    }
}
