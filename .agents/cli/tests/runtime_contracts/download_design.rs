use crate::support::{observe, repo};
use serde_json::{Value, json};

const GUIDE: &str = "---\nwebsite: https://linear.app\ncolors:\n  primary: \"#5E6AD2\"\n  canvas: \"#010102\"\n  ink: \"#f7f8f8\"\n---\n# Sample\n";

fn download(input: Value) -> Value {
    observe(
        repo(),
        r#"
        import { readFileSync } from 'node:fs';
        import { downloadDesign } from './scripts/download-design.mjs';
        const { site, body, status, type, offline, chunks } = JSON.parse(readFileSync(0, 'utf8'));
        const calls = [];
        let cancelled = false;
        let remaining = chunks;
        const request = async (url, options) => {
            calls.push({url, redirect: options.redirect, signal: options.signal instanceof AbortSignal});
            if (offline) throw new Error('offline');
            const bytes = chunks ? new ReadableStream({
                pull(controller) {
                    if (remaining-- > 0) controller.enqueue(new Uint8Array(65536));
                    else controller.close();
                },
                cancel() { cancelled = true; },
            }) : Array.isArray(body) ? Uint8Array.from(body) : body;
            return new Response(bytes, { status, headers: { 'Content-Type': type ?? 'text/markdown; charset=utf-8' } });
        };
        let result, error;
        try { result = await downloadDesign(site, request); }
        catch (e) { error = e.message; }
        console.log(JSON.stringify({result, error, calls, cancelled}));
    "#,
        input,
    )
}

fn site() -> Value {
    json!({"id": "linear", "domain": "linear.app"})
}

#[test]
fn requests_only_selected_guide_and_preserves_utf8() {
    let data = download(json!({"site": site(), "body": GUIDE}));
    assert_eq!(
        data["calls"],
        json!([{"url": "https://www.shadcn.io/design/linear/raw", "redirect": "error", "signal": true}])
    );
    assert_eq!(
        data["result"],
        json!({
            "text": GUIDE, "primary": "#5e6ad2", "canvas": "#010102", "ink": "#f7f8f8",
        })
    );
}

#[test]
fn supports_alternate_keys_and_www_prefix() {
    let text = GUIDE
        .replace("linear.app", "www.linear.app")
        .replace("primary:", "brand-green:")
        .replace("canvas:", "bg-base:")
        .replace("ink:", "text-base:")
        .replace('\n', "\r\n");
    let data = download(json!({"site": site(), "body": text}));
    assert_eq!(data["result"]["primary"], "#5e6ad2");
    assert_eq!(data["result"]["text"], text);
}

#[test]
fn invalid_selection_makes_no_request() {
    let data = download(json!({"site": {"id": "../x", "domain": "linear.app"}, "body": GUIDE}));
    assert!(data["error"].as_str().unwrap().contains("ID"), "{data}");
    assert_eq!(data["calls"], json!([]));
}

#[test]
fn rejects_redirects_bad_responses_and_malformed_guides() {
    for (mut input, expected) in [
        (json!({"status": 302}), "302"),
        (json!({"offline": true}), "download"),
        (json!({"body": GUIDE, "type": "text/html"}), "Markdown"),
        (json!({"body": "<html>"}), "YAML"),
        (json!({"body": [255]}), "UTF-8"),
        (
            json!({"body": GUIDE.replace("linear.app", "other.example")}),
            "domain",
        ),
        (json!({"body": GUIDE.replace("ink:", "ink: [")}), "YAML"),
        (
            json!({"body": GUIDE.replace("#010102", "#010102 <tag>")}),
            "color",
        ),
        (
            json!({"body": GUIDE.replace("primary:", "missing:")}),
            "color",
        ),
    ] {
        input["site"] = site();
        let data = download(input.clone());
        assert!(
            data["error"].as_str().unwrap_or("").contains(expected),
            "{input} => {data}"
        );
    }
}

#[test]
fn cancels_oversized_body_without_content_length() {
    let data = download(json!({"site": site(), "chunks": 8}));
    assert!(data["error"].as_str().unwrap().contains("256"), "{data}");
    assert_eq!(data["cancelled"], true);
}
