use super::{V, repo};
use std::{
    io::Write,
    process::{Command, Stdio},
};
pub fn js(source: &str, payload: V) -> V {
    let code = format!(
        r#"import {{readFileSync as readInput}} from "node:fs";
 const input=JSON.parse(readInput(0,"utf8"));
 const result=await (async()=>{{{source}}})();
 console.log(JSON.stringify(result??null));"#
    );
    let mut child = Command::new("node")
        .args(["--input-type=module", "-e", &code])
        .current_dir(repo())
        .env_remove("NODE_TEST_CONTEXT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(
        out.stdout
            .trim_ascii()
            .rsplit(|c| *c == b'\n')
            .next()
            .unwrap(),
    )
    .unwrap()
}
