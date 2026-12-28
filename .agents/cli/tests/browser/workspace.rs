use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::{Value as V, json};

const PROJECT: &str = "/tmp/test/reading-list";
const SAVE: &str = "save-books";
const SEARCH: &str = "search-library";

struct Simulation {
    state: V,
    requests: Vec<V>,
    errors: Vec<V>,
    offline: bool,
    reject_integration: bool,
}

impl Simulation {
    fn new() -> Self {
        let tasks = [
            (SAVE, "Сохранение книг через меню библиотеки".into(), "backlog"),
            (SEARCH, "Find books by author".into(), "running"),
            ("report-usage", "Export reading history".into(), "review"),
            ("view-stats", "Summarize the last month".into(), "waiting"),
            ("restore-books", "Restore archived books".into(), "blocked"),
            ("import-books", "Import bookmarks".into(), "failed"),
            ("read-paper", "A".repeat(190), "done"),
        ].into_iter().map(|(id, title, state)| {
            let depends = if state == "waiting" { json!([SAVE]) } else { json!([]) };
            let messages = if state == "running" {
                json!([{"id":1,"at":"2026-01-01T00:00:00.000Z","kind":"reply","text":"Keep the author index local? <img src=x>"}])
            } else { json!([]) };
            let mut task = json!({"id":id,"title":title,"state":state,"version":1,
                "section":if state=="done" {"Done"} else {"Next"}, "eligible":state=="backlog",
                "after":depends,"waiting":depends,"brief":title,
                "stage":if state=="running" {"implement"} else {""},
                "route":"feature","mode":"solo","messages":messages,"runs":[]});
            if state == "review" {
                task["diff"] = json!("+export const count = 1");
            }
            task
        }).collect::<Vec<_>>();
        Self {
            state: json!({"project":PROJECT,"version":"0.4.0","revision":"snapshot-1",
                "agent":"Demo","paused":false,"limit":1,"canWrite":true,"budgetMinutes":30,"tasks":tasks}),
            requests: Vec::new(),
            errors: Vec::new(),
            offline: false,
            reject_integration: true,
        }
    }

    fn task(&mut self, id: &V) -> &mut V {
        self.state["tasks"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|task| task["id"] == *id)
            .unwrap()
    }

    fn dispatch(&mut self, action: V) -> V {
        self.requests.push(action.clone());
        match action["action"].as_str().unwrap_or_default() {
            "integrate" if self.reject_integration => {
                return json!({"ok":false,"error":"Checkout changed"});
            }
            "integrate" => {
                let task = self.task(&action["id"]);
                task["state"] = json!("stopped");
                task["checkout"] = json!(PROJECT);
                self.state["revision"] = json!("snapshot-2");
            }
            "verify" => {
                let task = &mut self.state["tasks"][0];
                task["state"] = json!("verifying");
                task["reason"] = json!("");
            }
            "accept" if action["id"] == SAVE => {
                let task = &mut self.state["tasks"][0];
                task["state"] = json!("done");
                task["section"] = json!("Done");
            }
            "message" => {
                let task = self.task(&action["id"]);
                task["messages"].as_array_mut().unwrap().push(json!({
                    "id":2,"kind":"message","status":"sent","text":action["text"],
                }));
            }
            "start" => {
                let task = &mut self.state["tasks"][0];
                task["state"] = json!("queued");
                task["eligible"] = V::Bool(false);
            }
            _ => {}
        }
        json!({"ok":true})
    }

    fn routes(&mut self, request: &V) -> V {
        match request["route"].as_str().unwrap() {
            "state" if self.offline => json!({"abort":true}),
            "state" => json!({"status":200,"json":self.state}),
            "action" => {
                let result = self.dispatch(request["body"].clone());
                json!({"status":if result["ok"]==true {200} else {409},"json":result})
            }
            route => panic!("Unexpected browser route {route}"),
        }
    }

    fn action_count(&self, kind: &str) -> usize {
        self.requests
            .iter()
            .filter(|request| request["action"] == kind)
            .count()
    }
}

struct Browser {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    fixture: Simulation,
    width: u32,
}

impl Browser {
    fn start(root: &Path) -> Self {
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workspace/tests/ui.browser.mjs");
        let mut process = Command::new("node")
            .arg(script)
            .arg(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take().unwrap();
        let output = BufReader::new(process.stdout.take().unwrap());
        let mut browser = Self {
            process,
            input,
            output,
            fixture: Simulation::new(),
            width: 0,
        };
        browser.command(json!({"op":"launch"}));
        browser
    }

    fn send(&mut self, message: &V) {
        serde_json::to_writer(&mut self.input, message).unwrap();
        self.input.write_all(b"\n").unwrap();
        self.input.flush().unwrap();
    }

    fn command(&mut self, command: V) -> V {
        self.send(&command);
        loop {
            let mut line = String::new();
            let read = self.output.read_line(&mut line).unwrap();
            assert!(
                read > 0,
                "Playwright transport closed while running {command}"
            );
            let event: V =
                serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line}"));
            match event["kind"].as_str() {
                Some("reply") => {
                    assert!(
                        event["error"].is_null(),
                        "Workspace viewport {}. {command}: {}",
                        self.width,
                        event["error"]
                    );
                    return event["value"].clone();
                }
                Some("route") => {
                    let reply = self.fixture.routes(&event);
                    self.send(&json!({"routeReply":event["id"],"response":reply}));
                }
                Some("pageerror") => self.fixture.errors.push(event["error"].clone()),
                _ => panic!("Unexpected Playwright transport message {event}"),
            }
        }
    }

    fn open(&mut self, width: u32, address: &str) {
        self.width = width;
        self.fixture = Simulation::new();
        self.command(json!({"op":"context","width":width,"address":address}));
    }

    fn act(&mut self, target: V, method: &str, args: V) {
        self.command(json!({"op":"action","target":target,"method":method,"args":args}));
    }

    fn check(&mut self, target: V, matcher: &str, args: V) {
        self.command(json!({"op":"expect","target":target,"matcher":matcher,"args":args}));
    }

    fn visible(&mut self, target: V) {
        self.check(target, "toBeVisible", json!([]));
    }

    fn hidden(&mut self, target: V) {
        self.check(target, "toBeHidden", json!([]));
    }

    fn count(&mut self, target: V, count: usize) {
        self.check(target, "toHaveCount", json!([count]));
    }

    fn focused(&mut self, target: V) {
        self.check(target, "toBeFocused", json!([]));
    }

    fn enabled(&mut self, target: V, enabled: bool) {
        self.check(
            target,
            if enabled {
                "toBeEnabled"
            } else {
                "toBeDisabled"
            },
            json!([]),
        );
    }

    fn value(&mut self, target: V, value: &str) {
        self.check(target, "toHaveValue", json!([value]));
    }

    fn contains(&mut self, target: V, text: &str) {
        self.check(target, "toContainText", json!([text]));
    }

    fn press(&mut self, target: V, key: &str) {
        self.act(target, "press", json!([key]));
    }

    fn button(&mut self, name: &str) {
        self.press(first(role("button", name)), "Enter");
    }

    fn button_matching(&mut self, pattern: &str) {
        self.press(first(role_pattern("button", pattern)), "Enter");
    }

    fn keyboard(&mut self, key: &str) {
        self.command(json!({"op":"keyboard","key":key}));
    }

    fn show_list(&mut self) {
        if self.width <= 860 {
            self.button("Show tasks");
            self.focused(role("searchbox", ""));
        }
    }

    fn fits(&mut self) {
        assert_eq!(
            self.command(json!({"op":"fits"})),
            true,
            "overflow at {}",
            self.width
        );
    }

    fn capture(&mut self, name: &str) {
        if let Some(path) = std::env::var_os("WORKSPACE_SCREENSHOTS") {
            let path = Path::new(&path).join(format!("{name}-{}.png", self.width));
            self.command(json!({"op":"screenshot","path":path}));
        }
        self.fits();
    }

    fn await_request(&mut self, condition: impl Fn(&[V]) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !condition(&self.fixture.requests) {
            assert!(
                Instant::now() < deadline,
                "Expected browser request: {:?}",
                self.fixture.requests
            );
            self.command(json!({"op":"idle"}));
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // The browser subprocess owns its contexts. EOF triggers its cleanup.
        let _ = self.input.write_all(b"{\"op\":\"quit\"}\n");
        let _ = self.input.flush();
        let _ = self.process.wait();
    }
}

fn role(role: &str, name: &str) -> V {
    json!({"role":role,"name":if name.is_empty(){None}else{Some(name)}})
}
fn role_pattern(role: &str, pattern: &str) -> V {
    json!({"role":role,"pattern":pattern})
}
fn text(text: &str, exact: bool) -> V {
    json!({"text":text,"exact":exact})
}
fn text_pattern(pattern: &str) -> V {
    json!({"textPattern":pattern})
}
fn css(selector: &str) -> V {
    json!({"css":selector})
}
fn first(mut target: V) -> V {
    target["first"] = json!(true);
    target
}
fn inside(mut target: V, parent: V) -> V {
    target["inside"] = parent;
    target
}

pub(super) fn verify(root: &Path, address: &str) {
    let mut page = Browser::start(root);
    for width in [1440, 390] {
        page.open(width, address);
        journey(&mut page);
        assert_eq!(page.fixture.errors, Vec::<V>::new());
        page.command(json!({"op":"closeContext"}));
    }
}

fn journey(page: &mut Browser) {
    let searchbox = role("searchbox", "");
    let dialog = role("dialog", "");
    let preview = role_pattern("button", "Preview selected");
    let input = role("textbox", "Message text");
    let author = role_pattern("heading", "Find books by author");
    let all = role_pattern("radio", "All");
    let inbox = role_pattern("radio", "Inbox");
    let pipeline = role_pattern("radio", "Pipeline");
    let save = "Сохранение книг";
    let next = "Find books by author";
    page.visible(searchbox.clone());
    assert_eq!(page.command(json!({"op":"hash"})), "");
    page.capture("backlog");
    page.press(role("checkbox", "Select save-books"), "Space");
    page.button_matching("Preview selected");
    page.contains(dialog.clone(), PROJECT);
    assert!(page.fixture.requests.is_empty());
    page.capture("preview");
    page.keyboard("Escape");
    page.focused(preview);
    page.button_matching("Preview selected");
    page.act(
        role_pattern("checkbox", "Includes web UI"),
        "check",
        json!([]),
    );
    page.button_matching("Confirm start");
    page.await_request(|requests| {
        requests
            .first()
            .is_some_and(|request| request["ui"] == true)
    });
    page.await_request(|requests| requests.len() == 1);
    let first_action = &page.fixture.requests[0];
    assert_eq!(first_action["ids"], json!([SAVE]));
    assert_eq!(first_action["revision"], "snapshot-1");
    assert!(
        first_action["requestId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
    page.count(dialog.clone(), 0);
    page.show_list();
    page.act(all.clone(), "focus", json!([]));
    page.keyboard("/");
    page.focused(searchbox);
    page.button_matching(next);
    page.visible(author);
    page.count(css("img"), 0);
    page.act(input.clone(), "fill", json!(["Yes, keep it local."]));
    page.capture("thread");
    page.fixture.offline = true;
    page.visible(first(text("Disconnected", false)));
    page.value(input.clone(), "Yes, keep it local.");
    page.enabled(role("button", "Send message"), false);
    page.fixture.offline = false;
    page.enabled(role("button", "Send message"), true);
    page.button("Send message");
    page.value(input.clone(), "");
    page.visible(text("Yes, keep it local.", false));
    assert_eq!(page.fixture.requests[1]["action"], "message");
    page.act(
        json!({"label":"Message type"}),
        "selectOption",
        json!(["revise"]),
    );
    page.act(input.clone(), "fill", json!(["Use an offline index"]));
    page.button("Preview revision");
    page.capture("revision");
    page.button("Apply revision");
    page.await_request(|requests| requests.len() == 3);
    assert_eq!(page.fixture.requests[2]["action"], "revise");
    page.count(dialog.clone(), 0);
    page.show_list();
    page.act(all.clone(), "focus", json!([]));
    page.keyboard("ArrowRight");
    page.keyboard("ArrowRight");
    page.check(inbox.clone(), "toBeChecked", json!([]));
    page.count(role_pattern("button", save), 0);
    page.button_matching("Export reading history");
    page.hidden(text("+export const count = 1", false));
    page.press(text("Changes", true), "Enter");
    page.visible(text("+export const count = 1", false));
    page.capture("review");
    page.button("Accept result");
    assert_eq!(page.fixture.requests.len(), 3);
    page.button("Confirm acceptance");
    page.await_request(|requests| requests.len() == 4);
    assert_eq!(page.fixture.requests[3]["action"], "accept");
    page.count(dialog.clone(), 0);
    page.button("Switch to dark theme");
    page.capture("dark");
    page.show_list();
    page.button_matching("Restore archived books");
    page.act(input.clone(), "fill", json!(["Only restore recent books."]));
    page.button("Send answer");
    page.await_request(|requests| {
        requests
            .get(4)
            .is_some_and(|request| request["action"] == "answer")
    });
    page.value(input, "");
    page.show_list();
    page.act(inbox, "focus", json!([]));
    page.keyboard("ArrowLeft");
    page.keyboard("ArrowLeft");
    page.check(all, "toBeChecked", json!([]));
    page.button_matching("AAAA");
    if page.width <= 860 {
        page.focused(role("button", "Show tasks"));
    }
    page.fits();
    page.button("Runs");
    page.visible(text("No runs recorded.", false));

    page.fixture.state["limit"] = json!(2);
    for task in &mut page.fixture.state["tasks"].as_array_mut().unwrap()[..2] {
        let id = task["id"].as_str().unwrap().to_owned();
        task["state"] = json!("integrate");
        task["stage"] = json!("verify");
        task["checkout"] = json!(format!("/workers/{id}"));
        task["runs"] = json!([{"id":format!("{id}-run"),"state":"integrate"}]);
        task["diff"] = json!(format!(
            "diff --git a/test b/test\n{}",
            "+new line\n".repeat(200)
        ));
    }
    let integrate = role_pattern("button", "^Integrate$");
    let open_save = role("button", "Open save-books");
    let status = css("article .status");
    page.command(json!({"op":"reload"}));
    page.act(pipeline.clone(), "click", json!([]));
    page.button_matching(save);
    if page.width == 1440 {
        page.button("Switch to light theme");
    }
    page.button_matching("^Integrate$");
    page.button("Confirm integration");
    page.contains(dialog.clone(), "Checkout changed");
    let mut toast = role("status", "");
    toast["hasText"] = json!("Integrated save-books");
    page.count(toast.clone(), 0);
    page.fixture.reject_integration = false;
    page.button("Confirm integration");
    page.count(dialog.clone(), 0);
    page.visible(toast.clone());
    page.contains(toast.clone(), "Verify");
    page.check(status.clone(), "toHaveText", json!(["Ready to verify"]));
    page.enabled(role_pattern("button", "^Verify$"), true);
    page.capture("integrated");
    page.show_list();
    page.button_matching(next);
    page.enabled(integrate.clone(), false);
    page.visible(open_save.clone());
    page.capture("integration-wait");
    page.button("Open save-books");
    page.check(status, "toHaveText", json!(["Ready to verify"]));
    assert_eq!(page.fixture.action_count("integrate"), 2);
    page.check(toast.clone(), "toHaveCount", json!([0,{"timeout":8000}]));
    page.command(json!({"op":"reload"}));
    page.visible(role_pattern("button", "Ready to verify.*save-books"));
    page.count(toast, 0);
    page.act(pipeline, "click", json!([]));
    {
        let task = &mut page.fixture.state["tasks"][0];
        task["state"] = json!("failed");
        task["reason"] = json!(format!(
            "{}Code style issues found in 7 files. Run Prettier with --write to fix.",
            "npm warn deprecated\n".repeat(60)
        ));
        task["events"] = json!([{"stage":"verify","action":"verify","result":"Check failed"}]);
    }
    page.visible(role_pattern("button", "Verification failed.*save-books"));
    page.visible(role_pattern(
        "button",
        "Waiting to integrate.*search-library",
    ));
    page.button_matching(next);
    page.enabled(integrate.clone(), false);
    page.button("Open save-books");
    page.visible(text("Formatting issues in 7 files.", false));
    page.contains(css("[aria-current=\"step\"]"), "Verify");
    page.check(
        role_pattern("button", "^Retry checks$"),
        "toBeInViewport",
        json!([]),
    );
    let warnings = text_pattern("npm warn deprecated");
    page.hidden(warnings.clone());
    page.capture("failed-check");
    page.press(text("Check output", true), "Enter");
    page.visible(warnings);
    page.press(text("Check output", true), "Enter");
    page.button_matching("^Resume agent$");
    page.contains(dialog.clone(), "another agent run");
    page.keyboard("Escape");
    page.button_matching("^Retry checks$");
    page.button("Verify candidate");
    page.await_request(|requests| {
        requests
            .last()
            .is_some_and(|request| request["action"] == "verify")
    });
    assert_eq!(page.fixture.action_count("retry"), 0);
    page.contains(css(".decision-title"), "Verifying");
    {
        let task = &mut page.fixture.state["tasks"][0];
        task["state"] = json!("review");
        task["stage"] = json!("deliver");
        task["report"] = json!("Checks passed");
    }
    page.button("Accept result");
    page.button("Confirm acceptance");
    page.contains(css(".decision-title"), "Done");
    page.show_list();
    page.visible(role_pattern("button", "Done.*save-books"));
    page.button_matching(next);
    page.enabled(integrate, true);
    page.count(open_save.clone(), 0);
    page.button_matching("^Integrate$");
    page.enabled(role("button", "Confirm integration"), true);
    page.fixture.state["revision"] = json!("new-owner");
    {
        let task = &mut page.fixture.state["tasks"][0];
        task["state"] = json!("verifying");
        task["stage"] = json!("verify");
        task["section"] = json!("Now");
    }
    page.contains(dialog.clone(), "Finish save-books");
    page.count(role("button", "Confirm integration"), 0);
    page.act(inside(open_save, dialog), "click", json!([]));
    page.contains(css(".decision-title"), "Verifying");
    assert_eq!(page.fixture.action_count("integrate"), 2);
    page.fits();
}
