use crate::support::observe;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};

fn load(cache: &Path, input: &str, body: &str) -> Value {
    observe(
        cache,
        r#"
        import { readFileSync } from 'node:fs';
        import { syntheticFixture } from './.agents/scripts/fixture-cache.mjs';
        const {input, body} = JSON.parse(readFileSync(0, 'utf8'));
        let calls = 0;
        const generate = body === 'new' ? async () => { calls++; return Buffer.from('new'); } : async () => {
            calls++;
            return Buffer.from(body);
        };
        const copy = await syntheticFixture(process.env.BROCCOLI_FIXTURE_ROOT, input, generate);
        console.log(JSON.stringify({copy: String(copy), calls}));
    "#,
        json!({"input": input, "body": body}),
    )
}

fn only_file(dir: &Path) -> std::path::PathBuf {
    let mut entries = fs::read_dir(dir).unwrap();
    let file = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    file
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn private_cache() -> tempfile::TempDir {
    let cache = tempfile::tempdir().unwrap();
    chmod(cache.path(), 0o700);
    cache
}

#[test]
fn reuses_immutable_synthetic_fixture_inputs_through_separate_run_copies() {
    let cache = private_cache();
    let observed = observe(
        cache.path(),
        r#"
        import { syntheticFixture } from './.agents/scripts/fixture-cache.mjs';
        let calls = 0;
        const get = () => syntheticFixture(process.env.BROCCOLI_FIXTURE_ROOT, 'color', async () => {
            calls++;
            return Buffer.from('red');
        });
        const first = await get(), second = await get();
        first.fill(0);
        console.log(JSON.stringify({second: String(second), third: String(await get()), calls}));
    "#,
        Value::Null,
    );
    assert_eq!(
        observed,
        json!({"second": "red", "third": "red", "calls": 1})
    );
}

#[test]
fn invalidates_changed_fixture_inputs_and_recovers_from_cache_corruption() {
    let cache = private_cache();
    let dir = cache.path();
    assert_eq!(load(dir, "red", "red"), json!({"copy": "red", "calls": 1}));
    let file = only_file(dir);
    chmod(&file, 0o600);
    fs::write(&file, "broken").unwrap();
    chmod(&file, 0o400);
    assert_eq!(load(dir, "red", "red"), json!({"copy": "red", "calls": 1}));
    fs::remove_file(file).unwrap();
    assert_eq!(load(dir, "red", "red"), json!({"copy": "red", "calls": 1}));
    assert_eq!(
        load(dir, "blue", "blue"),
        json!({"copy": "blue", "calls": 1})
    );
    assert_eq!(load(dir, "blue", "new"), json!({"copy": "new", "calls": 1}));
}

#[test]
fn concurrent_generators_publish_complete_bytes_only() {
    let cache = private_cache();
    let observed = observe(
        cache.path(),
        r#"
        import { syntheticFixture } from './.agents/scripts/fixture-cache.mjs';
        const cache = process.env.BROCCOLI_FIXTURE_ROOT;
        const copies = await Promise.all(Array.from({length: 8},
            () => syntheticFixture(cache, 'clip', async () => Buffer.alloc(50000, 7))));
        let error;
        try { await syntheticFixture(cache, 'clip', async () => ({passed: true})); }
        catch (e) { error = e.constructor.name; }
        console.log(JSON.stringify({copies: copies.map(copy => ({
            size: copy.length, allExpected: copy.every(byte => byte === 7)
        })), error}));
    "#,
        Value::Null,
    );
    assert_eq!(
        observed["copies"],
        json!(vec![json!({"size": 50000, "allExpected": true}); 8])
    );
    assert_eq!(observed["error"], "TypeError");
    assert!(only_file(cache.path()).is_file());
}

#[test]
fn unsafe_or_unavailable_caches_leave_unrelated_files_alone() {
    let cache = private_cache();
    let other = tempfile::tempdir().unwrap();
    let target = other.path().join("data");
    fs::write(&target, "private").unwrap();
    load(cache.path(), "input", "1");
    let file = only_file(cache.path());
    chmod(&file, 0o600);
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_len(20 * 1024 * 1024)
        .unwrap();
    chmod(&file, 0o400);
    assert_eq!(load(cache.path(), "input", "2")["copy"], "2");
    fs::remove_file(&file).unwrap();
    symlink(&target, &file).unwrap();
    assert_eq!(load(cache.path(), "input", "3")["copy"], "3");
    assert_eq!(fs::read_to_string(&target).unwrap(), "private");
    assert_eq!(fs::read_to_string(&file).unwrap(), "private");
    let link = cache.path().join("link");
    symlink(other.path(), &link).unwrap();
    assert_eq!(load(&link.join(""), "input", "4")["copy"], "4");
    assert_eq!(load(&target, "input", "5")["copy"], "5");
    chmod(other.path(), 0o755);
    assert_eq!(load(other.path(), "input", "6")["copy"], "6");
    assert_eq!(only_file(other.path()), target);
}
