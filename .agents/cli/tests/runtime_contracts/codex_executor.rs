use crate::support::{observe, put};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

fn fake() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "codex",
        r#"#!/usr/bin/env node
const fs = require("node:fs");
const args = process.argv.slice(2);
const packet = JSON.parse(fs.readFileSync(0, "utf8"));
const contract = args[args.indexOf("--output-schema") + 1];
fs.writeFileSync("observed", JSON.stringify({
    args, packet, contract, schema: JSON.parse(fs.readFileSync(contract)),
    secret: process.env.BROCCOLI_TEST_SECRET, worker: process.env.BROCCOLI_STAGE_WORKER
}));
if (packet.timeout) setInterval(() => {}, 1000);
console.error("private diagnostic");
fs.writeFileSync(args[args.indexOf("-o") + 1], JSON.stringify(packet.result));
console.log(JSON.stringify({type:"item.completed", text:"private diagnostic"}));
if (packet.failed) process.exit(1);
if (packet.invalid) console.log("private diagnostic");
if (!packet.incomplete) process.stdout.write(JSON.stringify({
    type:"turn.completed", usage:{ input_tokens:15, cached_input_tokens:packet.cached ?? 3, output_tokens:4 }
}));
"#,
    );
    fs::set_permissions(dir.path().join("codex"), fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn execute(root: &Path, packet: Value, options: Value) -> Value {
    observe(
        root,
        r#"
        import {readFileSync} from 'node:fs';
        import {execute} from './.agents/scripts/codex-executor.mjs';
        const cwd = process.env.BROCCOLI_FIXTURE_ROOT;
        const {packet, options} = JSON.parse(readFileSync(0, 'utf8'));
        process.env.PATH = cwd + ':' + process.env.PATH;
        process.env.BROCCOLI_TEST_SECRET = 'not-for-worker';
        let reply, error;
        try { reply = await execute({cwd, packet, ...options}); }
        catch (e) { error = e.message; }
        console.log(JSON.stringify({reply, error}));
    "#,
        json!({"packet":packet, "options":options}),
    )
}

fn result() -> Value {
    json!({"status": "ready", "artifacts": ["docs/plan.md"], "summary": "Plan", "evidence": ["Checked design"]})
}

#[test]
fn uses_stdin_fresh_sessions_explicit_authority_validated_result_and_usage() {
    let temp = fake();
    for (write, sandbox) in [(false, "read-only"), (true, "workspace-write")] {
        let packet = json!({"result":result(), "task":"internal prompt"});
        let output = execute(
            temp.path(),
            packet.clone(),
            json!({"write":write,"model":"test-model","effort":"medium"}),
        );
        let mut reply = output["reply"].as_object().cloned().unwrap();
        let usage = reply.remove("usage").unwrap();
        assert_eq!(Value::Object(reply), result());
        assert_eq!(
            usage,
            json!({"model":"test-model", "inputTokens":15, "cachedInputTokens":3, "outputTokens":4, "elapsedMs": usage["elapsedMs"]})
        );
        let seen: Value =
            serde_json::from_slice(&fs::read(temp.path().join("observed")).unwrap()).unwrap();
        assert!(seen.get("secret").is_none());
        assert_eq!(seen["worker"], "1");
        assert_eq!(seen["packet"], packet);
        let args = seen["args"].as_array().unwrap();
        assert_eq!(
            args[..5],
            ["exec", "--ephemeral", "--json", "--sandbox", sandbox].map(Value::from)
        );
        assert_eq!(args.last().unwrap(), "-");
        assert!(!seen["args"].to_string().contains("internal prompt"));
        let mut required = seen["schema"]["required"].as_array().unwrap().clone();
        required.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        assert_eq!(
            required,
            ["artifacts", "evidence", "status", "summary"].map(Value::from)
        );
        assert!(!Path::new(seen["contract"].as_str().unwrap()).exists());
    }
}

#[test]
fn rejects_bad_worker_results_without_exposing_logs() {
    let temp = fake();
    let mutated = |key: &str, value: Value| {
        let mut payload = result();
        payload[key] = value;
        json!({"result":payload})
    };
    for option in [
        json!({"failed":true}),
        json!({"invalid":true}),
        json!({"incomplete":true}),
        json!({"cached":30}),
        mutated("artifacts", json!(["../private"])),
        mutated("usage", json!({})),
        mutated("status", json!("ok")),
    ] {
        let mut packet = json!({"result":result()});
        packet
            .as_object_mut()
            .unwrap()
            .extend(option.as_object().unwrap().clone());
        let output = execute(temp.path(), packet, json!({}));
        let error = output["error"].as_str().unwrap();
        assert!(!error.contains("private"), "{output}");
    }
    let timeout = execute(
        temp.path(),
        json!({"result":result(),"timeout":true}),
        json!({"timeoutMs":200}),
    );
    assert!(timeout["error"].as_str().unwrap().contains("timed out"));
    let invalid = execute(
        temp.path(),
        json!({"result":result()}),
        json!({"write":"true"}),
    );
    assert!(invalid["error"].as_str().unwrap().contains("Invalid"));
}
