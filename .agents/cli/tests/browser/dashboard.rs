use super::*;
use std::{
    io::Write,
    process::{ChildStdin, ChildStdout},
};

struct Browser {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}
impl Drop for Browser {
    fn drop(&mut self) {
        self.input.take();
        let status = self.child.wait().unwrap();
        if !std::thread::panicking() {
            assert!(status.success())
        }
    }
}
impl Browser {
    fn open(root: &Path) -> Self {
        let mut child = Command::new("node")
            .current_dir(repo())
            .arg("tests/monitor.browser.mjs")
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
        }
    }
    #[track_caller]
    fn call(&mut self, name: &str, action: &str, value: V) -> V {
        writeln!(
            self.input.as_mut().unwrap(),
            "{}",
            json!([name, action, value])
        )
        .unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let mut response: V = serde_json::from_str(&line)
            .unwrap_or_else(|_| panic!("No browser response for {name} {action}: {line}"));
        assert!(
            response.get("error").is_none(),
            "{name} {action}: {response}"
        );
        response["result"].take()
    }
    #[track_caller]
    fn step(&mut self, name: &str, action: &str) {
        self.call(name, action, V::Null);
    }
    #[track_caller]
    fn press(&mut self, name: &str) {
        self.call(name, "press", json!("Enter"));
    }
    #[track_caller]
    fn key(&mut self, key: &str) {
        self.call("page", "key", json!(key));
    }
    #[track_caller]
    fn contains(&mut self, name: &str, text: &str) {
        self.call(name, "toContainText", json!(text));
    }
    #[track_caller]
    fn fits(&mut self) {
        assert_eq!(self.call("page", "fits", V::Null), true)
    }
    fn viewport(&mut self, width: u32, height: u32) {
        self.call("page", "width", json!([width, height]));
    }
}

fn record_attempt(root: &Path, failed: bool) {
    let mut s = state(root, "one");
    let (status, stage, reason, duration) = if failed {
        ("blocked", "verify", "Retry the browser", 1500)
    } else {
        ("active", "deliver", "Checks passed", 200)
    };
    let mut verification = json!({"level":"focused","reason":"Web files changed","durationMs":duration,
 "steps":[{"name":"Types","status":if failed{"passed"}else{"reused"},"durationMs":if failed{800}else{0}},
 {"name":"Browser smoke","status":if failed{"failed"}else{"passed"},"durationMs":180}]});
    if !failed {
        verification["sourceDurationMs"] = json!(61000)
    }
    s["status"] = json!(status);
    s["stage"] = json!(stage);
    s["history"].as_array_mut().unwrap().push(json!({"at":chrono::Utc::now().to_rfc3339(),"stage":"verify","action":"verify","status":status,"result":reason,"verification":verification}));
    put(
        root,
        ".work/one.yaml",
        &serde_saphyr::to_string(&s).unwrap(),
    );
}
fn historical(root: &Path) {
    let rev = "e".repeat(40);
    let at = chrono::Utc::now().to_rfc3339();
    let s = json!({"version":1,"change":"legacy-report","goal":"Historical report with incomplete visual review","route":"feature","mode":"solo","stage":"deliver","status":"done","revision":rev,"scope":["ui"],"history":[
 {"at":at,"stage":"verify","action":"verify","status":"active","revision":rev,"result":"Original test run passed","verification":{"level":"full","steps":[{"name":"Checks","status":"passed"}]}},
 {"at":at,"stage":"deliver","action":"pass","status":"done","revision":rev,"result":"Delivered by earlier workflow"}]});
    put(
        root,
        ".work/legacy-report.yaml",
        &serde_saphyr::to_string(&s).unwrap(),
    );
    js(
        "process.chdir(input);(await import(input+'/.agents/scripts/legacy.mjs')).captureLegacy()",
        json!(root),
    );
}
pub fn verify(root: &Path) {
    let run = |args: &[&str]| {
        checked(
            Command::new("node")
                .current_dir(root)
                .arg(".agents/scripts/workflow.mjs")
                .args(args)
                .env("CODEX_THREAD_ID", "synthetic-chat"),
            0,
        );
    };
    let observe = |mut event: V| {
        event["session_id"] = json!("synthetic-chat");
        let mut child = Command::new("node")
            .current_dir(root)
            .arg(".agents/scripts/codex-hook.mjs")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.to_string().as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
    };
    let mut b = Browser::open(root);
    b.step("page", "open");
    b.call("page", "title", json!("BroccoliHarness"));
    b.contains("#empty", "No tasks yet");
    b.step("dark", "toBeVisible");
    let initial = b.call(".monitor", "background", V::Null);
    b.press("dark");
    b.step("light", "toBeFocused");
    assert_ne!(b.call(".monitor", "background", V::Null), initial);
    b.step("page", "reload");
    b.step("light", "toBeVisible");
    b.call("light", "press", json!("Space"));
    assert_eq!(b.call(".monitor", "background", V::Null), initial);
    run(&["start", "one", "feature", "First project"]);
    b.call("#summary h1", "toHaveText", json!("First project"));
    run(&["work", "one", "lead", "lead", "Read the request"]);
    observe(json!({"hook_event_name":"PreToolUse","tool_name":"Bash","model":"gpt-6"}));
    run(&["finish", "one", "lead", "Checked scope"]);
    for evidence in ["Scope confirmed", "Requirements confirmed", "Layout ready"] {
        run(&["pass", "one", evidence]);
    }
    observe(
        json!({"hook_event_name":"SubagentStart","agent_id":"api","agent_type":"broccoli_implementer","model":"gpt-6-luna"}),
    );
    run(&["work", "one", "api", "implementer", "Verify retry behavior"]);
    run(&["work", "one", "web", "implementer", "Check focus recovery"]);
    b.viewport(1280, 800);
    b.call("#crew article", "toHaveCount", json!(2));
    b.step("current", "toBeInViewport");
    b.call("page", "textCount", json!(["Check focus recovery", 1]));
    b.call("lastWorker", "toBeInViewport", json!({"ratio":1}));
    b.contains("firstStage", "Main chat 1");
    b.contains("firstStage", "gpt-6");
    for text in [
        "Launch confirmed by Codex",
        "Launch unconfirmed",
        "Model unknown",
        "gpt-6-luna",
    ] {
        b.contains("#crew", text)
    }
    b.contains("#summary", "1 of 2 subagent IDs confirmed");
    b.press("activity");
    b.contains("firstEvent", "Check focus recovery");
    b.call("firstEvent", "toBeInViewport", json!({"ratio":1}));
    run(&[
        "start",
        "two",
        "research",
        "Second project",
        "--mode",
        "team",
    ]);
    run(&["pass", "two", "scope"]);
    run(&["work", "two", "ann", "analyst", "Collecting data"]);
    run(&["work", "two", "bob", "reviewer", "Checking <img src=x>"]);
    b.step("second", "focus");
    b.key("Enter");
    b.call("#crew article", "toHaveCount", json!(2));
    b.call("#crew img", "toHaveCount", json!(0));
    b.contains("current", "Data collection");
    run(&["finish", "two", "ann", "Sources verified"]);
    b.contains("#crew", "Sources verified");
    b.contains("#crew", "In progress");
    b.call("page", "animations", json!(["enter", "settle"]));
    b.call("activity", "press", json!("Space"));
    b.step("Codex", "click");
    b.call("page", "textVisible", json!("No events yet"));
    b.key("ArrowLeft");
    b.step("Workflow", "toBeChecked");
    b.contains("firstEvent", "Sources verified");
    b.step("page", "reduced");
    for width in [1440, 1280, 1024, 865, 768, 390, 320] {
        b.viewport(width, 844);
        b.fits();
        b.press("workflow");
        b.call("#crew article", "toHaveCount", json!(2));
        b.fits();
        b.press("activity");
    }
    b.press("workflow");
    b.press("picker");
    b.step("search", "toBeFocused");
    b.step("second", "toBeVisible");
    b.press("second");
    b.step("picker", "toBeFocused");
    b.step("page", "offline");
    b.contains("#connection", "Disconnected");
    for width in [390, 320] {
        b.viewport(width, 844);
        assert_eq!(b.call("header .left", "lines", V::Null), 1);
        b.fits();
    }
    b.call("#crew article", "toHaveCount", json!(2));
    run(&["block", "two", "Waiting for data"]);
    b.step("page", "online");
    b.contains("#summary", "Waiting for data");
    b.contains(".step.blocked", "Launch unconfirmed");
    b.fits();
    b.step("picker", "toBeFocused");
    b.key("/");
    b.step("search", "toBeFocused");
    b.press("filter");
    b.step("All", "focus");
    b.key("ArrowRight");
    b.step("In progress", "toBeChecked");
    b.step("In progress", "toBeFocused");
    b.call("second", "toHaveCount", json!(0));
    b.fits();
    b.key("Escape");
    b.step("picker", "toBeFocused");
    b.call("#summary h1", "toHaveText", json!("First project"));
    b.press("picker");
    b.call("search", "fill", json!("no-such-task"));
    b.call("page", "textVisible", json!("No matching tasks"));
    b.press("reset");
    b.step("search", "toBeFocused");
    b.step("All", "toBeChecked");
    b.step("second", "toBeVisible");
    b.press("second");
    b.call("#summary h1", "toHaveText", json!("Second project"));
    assert_eq!(b.call("page", "motion", V::Null), json!([]));
    b.step("page", "noStorage");
    b.step("page", "reload");
    b.step("#summary h1", "toBeVisible");
    b.press("dark");
    b.step("light", "toBeFocused");
    b.step("#summary h1", "toBeVisible");
    run(&["finish", "one", "api", "API checked"]);
    run(&["finish", "one", "web", "Focus checked"]);
    run(&["pass", "one", "Candidate ready"]);
    record_attempt(root, true);
    b.press("picker");
    b.press("first");
    b.contains("stages", "Retry the browser");
    b.step("steps", "toBeHidden");
    b.press("timing");
    b.step("timing", "toBeFocused");
    b.contains("steps", "Failed");
    b.fits();
    b.viewport(1280, 800);
    b.fits();
    b.step("page", "reduced");
    run(&["resume", "one", "Browser ready to retry"]);
    record_attempt(root, false);
    b.contains("timing", "1 reused");
    b.call("page", "textVisible", json!("Original focused run · 1m 1s"));
    b.step("timing", "toBeFocused");
    b.contains("steps", "Reused · 0 ms");
    b.contains("stages", "Development stage elapsed");
    b.contains("stages", "across 2 attempts");
    assert_eq!(b.call("page", "motion", V::Null), json!([]));
    b.press("activity");
    b.call("earlier", "press", json!("Space"));
    b.contains("allSteps", "Failed");
    historical(root);
    run(&["start", "current-task", "feature", "Current project"]);
    for width in [390, 1280] {
        b.viewport(width, 844);
        if width == 390 {
            b.press("picker")
        }
        b.step("debtHeading", "toBeVisible");
        if b.call("debt", "count", V::Null) == 0 {
            b.press("filter")
        }
        b.step("All", "focus");
        for _ in 0..4 {
            b.key("ArrowRight")
        }
        b.step("debt", "toBeFocused");
        b.step("debt", "toBeChecked");
        b.call("currentProject", "toHaveCount", json!(0));
        b.contains("historical", "Missing visual review");
        b.press("historical");
        b.contains("debtRegion", "Missing visual review");
        b.contains("currentStage", "Blocked Verification");
        if width == 390 {
            b.step("picker", "toBeFocused")
        }
        b.fits();
        if width == 390 {
            b.press("picker")
        }
        b.call("search", "fill", json!("unknown task"));
        b.call("page", "textVisible", json!("No matching tasks"));
        b.press("reset");
        b.step("All", "toBeChecked");
        b.step("search", "toBeFocused");
    }
    assert_eq!(b.call("page", "errors", V::Null), json!([]));
}
