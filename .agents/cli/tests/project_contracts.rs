// Project-level contracts. Use actual external tools at their process boundary.
#[path = "harness_flows/common.rs"]
#[allow(dead_code)]
mod common;
use common::*;
use serde_json::{Value as V, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
use tempfile::tempdir;

fn exec(path: &Path, file: &str, data: &str) {
    put(path, file, data);
    fs::set_permissions(path.join(file), fs::Permissions::from_mode(0o755)).unwrap();
}
fn json_file(path: &Path, file: &str) -> V {
    serde_json::from_str(&read(path, file)).unwrap()
}
#[path = "harness_flows/javascript.rs"]
mod javascript;
use javascript::js;
fn copy(root: &Path, file: &str) {
    let dest = root.join(file);
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    checked(
        Command::new("cp")
            .arg("-R")
            .arg(repo().join(file))
            .arg(dest),
        0,
    );
}
#[path = "project_contracts/evals.rs"]
mod evals;
#[path = "project_contracts/knowledge.rs"]
mod knowledge;
#[path = "project_contracts/modular_install.rs"]
mod modular_install;
#[path = "project_contracts/plans.rs"]
mod plans;
#[path = "project_contracts/products.rs"]
mod products;
#[path = "project_contracts/routing.rs"]
mod routing;
#[path = "project_contracts/cli.rs"]
mod rust_cli;
#[path = "project_contracts/stages.rs"]
mod stages;
#[path = "project_contracts/verification.rs"]
mod verification;

#[path = "project_contracts/design.rs"]
mod shadcn_default;

mod browser_worker_budget {
    use super::*;

    #[test]
    fn bound_concurrent_views() {
        let result = js(
            r#"
const {captureWidths}=await import('./.agents/scripts/ui-capture.mjs');
const peaks=[];
for(const setting of [undefined,'1','2']){
 if(setting===undefined)delete process.env.BROCCOLI_UI_WORKERS;
 else process.env.BROCCOLI_UI_WORKERS=setting;
 let active=0,peak=0;
 const done=[];
 await captureWidths(async width=>{
   peak=Math.max(peak,++active);
   await new Promise(resolve=>setImmediate(resolve));
   --active;done.push(width);
 });
 peaks.push([peak,active,done.sort()]);
}
return peaks;
"#,
            V::Null,
        );
        for (index, peak) in [2, 1, 2].iter().enumerate() {
            assert_eq!(result[index], json!([peak, 0, ["narrow", "wide"]]));
        }
    }

    #[test]
    fn reject_unsafe_runs() {
        let result = js(
            r#"
const {capture,captureWidths}=await import('./.agents/scripts/ui-capture.mjs');
const assert=await import('node:assert/strict');
for(const value of ['0','3','1.5','two','']){
 process.env.BROCCOLI_UI_WORKERS=value;
 await assert.rejects(capture({}, {}, '', {}),/BROCCOLI_UI_WORKERS/);
}
process.env.BROCCOLI_UI_WORKERS='2';
let settled=false;
await assert.rejects(captureWidths(async width=>{
 if(width==='narrow')throw Error('failed width');
 await new Promise(resolve=>setImmediate(resolve));
 settled=true;
}),/failed width/);
return settled;
"#,
            V::Null,
        );
        assert_eq!(result, true);
    }
}

#[path = "project_contracts/skill_design_delivery.rs"]
mod skill_design_delivery;

#[path = "project_contracts/design_delivery.rs"]
mod design_delivery;
