use super::*;
use std::path::PathBuf;

struct Candidate {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Candidate {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        git(&root, &["init", "-q"]);
        put(&root, ".gitignore", "private.txt\n");
        put(&root, "data.txt", "original");
        put(&root, "remove.txt", "original");
        put(
            &root,
            "package.json",
            r#"{"scripts":{"check:ci":"node ci.cjs"}}"#,
        );
        put(&root, "ci.cjs", "");
        put(&root, "pnpm-workspace.yaml", "verifyDepsBeforeRun: false\n");
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "fixture"]);
        Self { root, _temp: temp }
    }

    fn product() -> Self {
        let f = Self::new();
        put(&f.root, ".gitignore", "target/\n");
        put(&f.root, "Cargo.lock", "# lock");
        put(&f.root, "Cargo.toml", "[workspace]");
        f
    }

    fn check(&self, options: V, setup: &str) -> V {
        // Keep this boundary on the real rollback runner and return observations
        // to the Rust test. The generated check command is a fixture.
        let source = format!(
            r#"
            const {{verifyCandidate}}=await import('./.agents/scripts/verify-candidate.mjs');
            const {{execFileSync}}=await import('node:child_process');
            const {{readFileSync}}=await import('node:fs');
            const {{join}}=await import('node:path');
            const {{root,opts}}=input;
            const git=(dir,...args)=>execFileSync('git',args,{{cwd:dir,encoding:'utf8'}});
            const revision=(dir=root)=>JSON.stringify([
                git(dir,'rev-parse','HEAD'),git(dir,'diff','--binary','HEAD'),
                git(dir,'diff','--cached','--binary'),
                git(dir,'ls-files','--others','--exclude-standard','-z').split('\0').filter(Boolean)
                    .map(path=>[path,readFileSync(join(dir,path),'utf8')]),
            ]);
            process.chdir(root);
            let env={{...process.env,...opts.env}};
            let steps=[];
            {setup}
            const result=verifyCandidate({{revision,sha:revision(),...opts,env,steps}});
            return {{result,steps}};
        "#
        );
        js(&source, json!({"root":self.root,"opts":options}))
    }
}

#[test]
fn reuses_opt_in_task_scoped_cargo_artifacts() {
    let f = Candidate::product();
    put(
        &f.root,
        "ci.cjs",
        r#"
        const fs=require('node:fs');
        const file=require('node:path').join(process.env.CARGO_TARGET_DIR,'artifact');
        require('node:assert/strict').equal(fs.existsSync(file),process.env.EXPECT==='warm');
        fs.writeFileSync(file,'compiled');
        if(process.env.EXPECT!=='warm') process.exitCode=7;
    "#,
    );
    let run =
        |expect| {
            f.check(json!({
        "source":f.root,"candidate":f.root,"state":{"change":"cache"},
        "versions":{"Cargo":"1","rustc":"1"},"plan":{"project":"product","level":"full"},
        "env":{"BROCCOLI_CARGO_CACHE":"1","EXPECT":expect},
    }), "delete env.CI; delete env.CARGO_TARGET_DIR;")
        };
    let cold = run("cold");
    assert_eq!(cold["result"]["status"], 7, "{cold}");
    let warm = run("warm");
    assert_eq!(warm["result"]["kind"], "passed", "{warm}");
}

#[test]
fn isolates_verification_cache_and_falls_back_when_reuse_is_unavailable() {
    let f = Candidate::product();
    let values = js(
        r#"
        const {withCargoCache}=await import('./.agents/scripts/cargo-cache.mjs');
        const {writeFileSync,rmSync,symlinkSync}=await import('node:fs');
        const {tmpdir}=await import('node:os');
        const {join}=await import('node:path');
        const options={source:input,candidate:input,env:{BROCCOLI_CARGO_CACHE:'1',PATH:process.env.PATH},
            state:{change:'cache'},versions:{Cargo:'1',rustc:'1'}};
        const run=(overrides={})=>withCargoCache({...options,...overrides},env=>{
            const dir=env.CARGO_TARGET_DIR;
            if(dir&&dir!=='explicit') writeFileSync(join(dir,'artifact'),'compiled');
            return {kind:'passed',dir};
        }).dir;
        const disabled=run({env:{}});
        const ci=run({env:{...options.env,CI:'1'}});
        const explicit=run({env:{...options.env,CARGO_TARGET_DIR:'explicit'}});
        const release=run({state:{change:'release-test'}});
        const first=run(), again=run();
        const differentTask=run({state:{change:'other'}});
        const differentVersion=run({versions:{Cargo:'1',rustc:'2'}});
        let busy;
        withCargoCache(options,()=>{busy=run();return {kind:'passed'};});
        writeFileSync(join(first,'artifact'),'corrupt');
        const recovered=run(), recoveredAgain=run();
        writeFileSync(join(input,'Cargo.lock'),'# changed');
        const changed=run();
        const cache=join(input,'target','broccoli-verify');
        rmSync(cache,{recursive:true});
        symlinkSync(tmpdir(),cache);
        return {disabled,ci,explicit,release,first,again,differentTask,differentVersion,busy,
            recovered,recoveredAgain,changed,unsafe:run()};"#,
        json!(f.root),
    );
    for key in ["disabled", "ci", "release", "busy", "unsafe"] {
        assert!(values[key].is_null(), "{key}: {values}");
    }
    assert_eq!(values["explicit"], "explicit");
    assert!(values["first"].is_string(), "{values}");
    assert_eq!(values["again"], values["first"]);
    for key in ["differentTask", "differentVersion", "recovered"] {
        assert!(values[key].is_string(), "{values}");
        assert_ne!(values[key], values["first"], "{key}: {values}");
    }
    assert_eq!(values["recoveredAgain"], values["recovered"]);
    assert!(values["changed"].is_string(), "{values}");
    assert_ne!(values["changed"], values["recovered"]);
}

#[test]
fn sealed_nested_cargo_cache_directories_are_replaced() {
    let f = Candidate::product();
    let values = js(
        r#"
        const {withCargoCache}=await import('./.agents/scripts/cargo-cache.mjs');
        const {mkdirSync,chmodSync}=await import('node:fs');
        const {join}=await import('node:path');
        const options={source:input,candidate:input,env:{BROCCOLI_CARGO_CACHE:'1',PATH:process.env.PATH},
            state:{change:'cache'},versions:{Cargo:'1',rustc:'1'}};
        const build=()=>withCargoCache(options,env=>{
            const deps=join(env.CARGO_TARGET_DIR,'debug','deps'); mkdirSync(deps,{recursive:true});
            return {kind:'passed',deps};
        }).deps;
        const first=build(), restored=build();
        chmodSync(first,0o500);
        try {
            const replacement=build();
            return {first,restored,replacement,replacementAgain:build()};
        } finally { chmodSync(first,0o700); }"#,
        json!(f.root),
    );
    assert!(values["first"].is_string(), "{values}");
    assert_eq!(values["first"], values["restored"]);
    assert!(values["replacement"].is_string(), "{values}");
    assert_ne!(values["first"], values["replacement"]);
    assert_eq!(values["replacement"], values["replacementAgain"]);
}

#[test]
fn standard_ci_needs_fresh_passing_results_after_candidate_script_replacement() {
    let f = Candidate::new();
    let root = &f.root;
    let runner = "node .agents/scripts/check-runner.mjs harness";
    let pkg = json!({"name":"broccoli-harness","scripts":{
        "check:project":format!("{runner} check"),"check:ci:project":format!("pnpm check:project && {runner} ci"),
        "check:ci":"node .agents/scripts/preflight.mjs --run check:ci:project",
    }});
    put(root, "package.json", &pkg.to_string());
    git(root, &["add", "package.json"]);
    git(root, &["commit", "-qm", "standard baseline"]);
    let base = json!({"verificationBase":git(root,&["rev-parse","HEAD"])});
    let bin = tempdir().unwrap();
    exec(
        bin.path(),
        "pnpm",
        r#"#!/usr/bin/env node
const rows=JSON.parse(process.env.ROWS);
if(rows.length) rows[0].passedTests=["x".repeat(70000)];
for(const row of rows) require('node:fs').appendFileSync(process.env.BROCCOLI_CHECK_TIMINGS_FILE,
    JSON.stringify({durationMs:1,status:'passed',...row})+'\n');
"#,
    );
    let check = |rows: Vec<V>, state: &V, expected| {
        let outcome = f.check(
            json!({"state":state,"plan":{"project":"harness","level":"full"},
            "env":{"BIN":bin.path(),"ROWS":json!(rows).to_string()}}),
            "env.PATH=env.BIN+':'+env.PATH;",
        );
        assert_eq!(outcome["result"]["kind"], expected, "{outcome}");
    };
    let mut complete: Vec<_> = [
        "Artifacts",
        "Rust tests",
        "Harness tests",
        "Workspace tests",
        "Workspace build",
        "Generated project and browser",
    ]
    .into_iter()
    .map(|name| json!({"name":name}))
    .collect();
    check(
        complete
            .iter()
            .filter(|row| row["name"] != "Rust tests")
            .cloned()
            .collect(),
        &base,
        "failed",
    );
    check(Vec::new(), &json!({}), "failed");
    check(complete.clone(), &base, "passed");
    put(root, "README.md", "Documentation");
    check(complete.clone(), &base, "failed");
    complete.push(json!({"name":"Markdown"}));
    check(complete.clone(), &base, "passed");
    put(
        root,
        "package.json",
        r#"{"scripts":{"check:ci":"node -v"}}"#,
    );
    check(Vec::new(), &base, "failed");
    check(complete[1..].to_vec(), &base, "failed");
    for status in ["failed", "reused"] {
        let mut rows = complete.clone();
        rows.push(json!({"name":"Harness tests","status":status}));
        check(rows, &base, "failed");
    }
    check(
        vec![json!({"name":"Custom","status":"failed"})],
        &json!({}),
        "failed",
    );
    check(Vec::new(), &json!({}), "passed");
}

#[test]
fn changed_candidate_inventory_invalidates_focused_retry_reuse() {
    let f = Candidate::new();
    let root = &f.root;
    let scripts = ".agents/scripts";
    for file in [
        "adopted.mjs",
        "check-runner.mjs",
        "test-results.mjs",
        "verify-candidate.mjs",
        "check-inventory.mjs",
        "verification-plan.mjs",
        "cargo-cache.mjs",
    ] {
        copy(root, &format!("{scripts}/{file}"));
    }
    let bin = tempdir().unwrap();
    exec(bin.path(), "pnpm", "#!/bin/sh\nexit 0\n");
    let retry = |expected| {
        let check = f.check(json!({"plan":{"level":"focused","project":"harness","groups":["docs"]},
            "reuse":[{"name":"Artifacts","durationMs":1,"status":"reused"}],"env":{"BIN":bin.path()}}),
            "env.PATH=env.BIN+':'+env.PATH;");
        assert_eq!(check["result"]["kind"], "passed", "{check}");
        let steps = check["steps"].as_array().unwrap();
        let artifacts = steps
            .iter()
            .find(|step| step["name"] == "Artifacts")
            .unwrap();
        assert_eq!(artifacts["status"], expected);
    };
    retry("reused");
    let path = format!("{scripts}/check-inventory.mjs");
    put(
        root,
        &path,
        &read(root, &path).replace("\"artifacts:validate\"", "\"custom:validate\""),
    );
    retry("passed");
}

#[test]
fn rollback_preflights_local_fixtures_space_and_manifest_paths() {
    let f = Candidate::new();
    put(&f.root, ".gitignore", "fixtures/\n");
    put(&f.root, "fixtures/book.json", "local");
    put(
        &f.root,
        "tests/book.test.ts",
        "readFileSync('fixtures/book.json')",
    );
    let run = |reserve| {
        f.check(
            json!({
                "plan":{"level":"full","project":"product"},
                "env":{"BROCCOLI_MIN_FREE_MIB":reserve,"CARGO_TARGET_DIR":f.root.join("shared")}
            }),
            "",
        )
    };
    let disk = run("4294967295");
    assert!(disk["result"]["detail"].as_str().unwrap().contains("space"));
    assert_eq!(disk["steps"][0]["name"], "Candidate preflight");
    assert_eq!(disk["steps"][0]["status"], "failed");
    let missing = run("0");
    assert!(
        missing["result"]["detail"]
            .as_str()
            .unwrap()
            .contains("fixtures/book.json")
    );
    put(&f.root, ".gitignore", "shared/\n");
    put(
        &f.root,
        "src/main.rs",
        r#"fn main(){println!("{}",env!("CARGO_MANIFEST_DIR"));}"#,
    );
    put(
        &f.root,
        "ci.cjs",
        r#"const {execFileSync}=require("node:child_process");
    const actual=execFileSync("cargo",["run","--quiet","--offline"],{encoding:"utf8"}).trim();
    require("node:assert/strict").equal(actual,process.cwd());"#,
    );
    put(
        &f.root,
        "Cargo.toml",
        "[package]\nname='probe'\nversion='0.1.0'\nedition='2021'\n",
    );
    git(&f.root, &["add", "."]);
    git(&f.root, &["commit", "-qm", "probe"]);
    put(&f.root, ".gitignore", "shared/\nCargo.lock\n");
    // Seed the shared target with a binary that embeds the original worktree.
    let shared = f.root.join("shared");
    let original = std::process::Command::new(env!("CARGO"))
        .current_dir(&f.root)
        .env("CARGO_TARGET_DIR", &shared)
        .args(["run", "--quiet", "--offline"])
        .output()
        .unwrap();
    assert!(original.status.success(), "{original:?}");
    assert_eq!(
        String::from_utf8(original.stdout).unwrap().trim(),
        f.root.to_str().unwrap()
    );
    let binary = shared
        .join("debug")
        .join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    let before = std::fs::metadata(&binary).unwrap().modified().unwrap();
    put(
        &f.root,
        ".cargo/config.toml",
        &format!("[build]\ntarget-dir = '{}'\n", shared.display()),
    );
    for external in [true, false] {
        let result = if external {
            run("0")
        } else {
            f.check(json!({"plan":{"level":"full","project":"product"}}),
                "delete env.CARGO_TARGET_DIR; delete env.CARGO_BUILD_TARGET_DIR; delete env.BROCCOLI_CARGO_CACHE;")
        };
        assert_eq!(result["result"]["kind"], "passed", "{result}");
        assert_eq!(
            std::fs::metadata(&binary).unwrap().modified().unwrap(),
            before
        );
    }
}
