#![cfg(unix)]

mod adaptive_delivery {
    use serde_json::{Value, json};
    use std::{
        fs,
        io::{BufRead, BufReader, Read},
        os::unix::fs::symlink,
        path::PathBuf,
        process::{Child, Command, Output, Stdio},
        thread,
    };
    use tempfile::TempDir;

    const CLI: &str = env!("CARGO_BIN_EXE_broccoli");

    fn message(output: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    }

    fn passed(output: Output) -> String {
        assert_eq!(output.status.code(), Some(0), "{}", message(&output));
        String::from_utf8(output.stdout).unwrap()
    }

    fn rejected(output: Output, expected: &str) -> String {
        let message = message(&output);
        assert_eq!(output.status.code(), Some(1), "{message}");
        assert!(message.contains(expected), "{message}");
        message
    }

    struct Fixture {
        _root: TempDir,
        project: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            passed(
                Command::new(CLI)
                    .current_dir(root.path())
                    .args(["generator", "create", "project"])
                    .output()
                    .unwrap(),
            );
            let project = root.path().join("project");
            fs::create_dir_all(project.join(".work")).unwrap();
            fs::write(project.join(".work/specialist-limit"), "1\n").unwrap();
            let fixture = Self {
                _root: root,
                project,
            };
            for id in ["one", "two", "three"] {
                passed(fixture.run(&[
                    "start",
                    id,
                    "adaptive",
                    "Fix typo",
                    "--worktree",
                    "off",
                    "--mode",
                    "auto",
                ]));
            }
            fixture
        }

        fn command(&self, args: &[&str]) -> Command {
            let mut command = Command::new(CLI);
            command
                .current_dir(&self.project)
                .arg("workflow")
                .args(args);
            command
        }

        fn run(&self, args: &[&str]) -> Output {
            self.command(args).output().unwrap()
        }

        fn work(&self, id: &str) -> Output {
            self.run(&["work", id, "worker", "implementer", "Edit"])
        }

        fn view(&self, id: &str) -> Value {
            serde_json::from_str(&passed(self.run(&["handoff", id]))).unwrap()
        }

        fn git(&self, args: &[&str]) {
            passed(
                Command::new("git")
                    .current_dir(&self.project)
                    .args([
                        "-c",
                        "user.name=Fixture",
                        "-c",
                        "user.email=test@example.invalid",
                        "-c",
                        "core.hooksPath=/dev/null",
                        "-c",
                        "commit.gpgsign=false",
                    ])
                    .args(args)
                    .output()
                    .unwrap(),
            );
        }
    }

    // A wait test must terminate its CLI process even if an assertion fails while it is stopped.
    struct WaitingChild(Child);

    impl WaitingChild {
        fn start(command: &mut Command) -> (Self, BufReader<std::process::ChildStderr>) {
            let mut child = Self(
                command
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap(),
            );
            let mut stderr = BufReader::new(child.0.stderr.take().unwrap());
            let mut queued = String::new();
            stderr.read_line(&mut queued).unwrap();
            assert!(queued.contains("Queued"), "{queued}");
            (child, stderr)
        }

        fn signal(&self, signal: libc::c_int) {
            // The child is owned and has not been reaped, so its process ID is still reserved.
            assert_eq!(
                unsafe { libc::kill(self.0.id().try_into().unwrap(), signal) },
                0
            );
        }
    }

    impl Drop for WaitingChild {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    #[test]
    fn workflows_share_specialist_slots_and_resume_in_queue_order() {
        let fixture = Fixture::new();
        let (one, two) = thread::scope(|scope| {
            let one = scope.spawn(|| fixture.work("one"));
            let two = fixture.work("two");
            (one.join().unwrap(), two)
        });
        assert_ne!(
            one.status.success(),
            two.status.success(),
            "{}{}",
            message(&one),
            message(&two)
        );
        let (active, waiting) = if one.status.success() {
            ("one", "two")
        } else {
            ("two", "one")
        };
        rejected(fixture.work(waiting), "Queued at position 1");
        rejected(fixture.work("three"), "Queued at position 2");
        passed(fixture.run(&["work", "three", "lead", "implementer", "Coordinate"]));
        passed(fixture.run(&["finish", active, "worker", "Done"]));
        rejected(fixture.work("three"), "Queued at position 2");
        passed(fixture.work(waiting));
        assert_eq!(fixture.view(waiting)["crew"][0]["action"], "work");
        passed(fixture.run(&["cancel", waiting, "worker", "Stopped"]));
        passed(fixture.work("three"));
    }

    #[test]
    fn stale_or_duplicate_reservations_cannot_consume_specialist_slots() {
        let fixture = Fixture::new();
        passed(fixture.work("one"));
        assert!(passed(fixture.work("one")).contains("Already recorded"));
        rejected(fixture.work("two"), "Queued");
        let view = fixture.view("three");
        let event = |result| {
            fixture.run(&["event", "three", &json!({
                "id":"launch", "stage":view["stage"], "attempt":view["attempt"],
                "revision":view["revision"], "agent":"other", "role":"implementer", "action":"work", "result":result,
            }).to_string()])
        };
        rejected(event("Edit"), "Queued at position 2");
        rejected(event("Changed"), "Conflicting");
        passed(fixture.run(&["block", "two", "Abandoned"]));
        passed(fixture.run(&["block", "one", "Failed"]));
        passed(event("Edit"));
        assert!(passed(event("Edit")).contains("Already recorded"));
        passed(fixture.run(&["resume", "one", "Retry"]));
        rejected(fixture.work("one"), "Queued at position 1");
        passed(
            fixture.run(&[
                "event",
                "three",
                &json!({
                    "id":"stop", "stage":view["stage"], "attempt":view["attempt"],
                    "agent":"other", "action":"cancel", "result":"Stopped",
                })
                .to_string(),
            ]),
        );
        passed(fixture.work("one"));
    }

    #[test]
    fn withdraw_abandoned_requests_and_protect_review_eligibility() {
        let fixture = Fixture::new();
        passed(fixture.work("one"));
        rejected(fixture.work("two"), "Queued");
        rejected(fixture.work("three"), "Queued");
        assert!(
            passed(fixture.run(&["cancel", "two", "worker", "Withdraw"])).contains("withdrawn")
        );
        passed(fixture.run(&["finish", "one", "worker", "Done"]));
        for agent in ["worker", "lead"] {
            rejected(
                fixture.run(&["work", "one", agent, "reviewer", "Review"]),
                "independent",
            );
        }
        passed(fixture.work("three"));
        assert_eq!(fixture.view("two")["crew"], json!([]));
    }

    #[test]
    fn await_a_client_launch_across_release_and_reject_conflicting_manual_launches() {
        let fixture = Fixture::new();
        passed(fixture.work("one"));
        rejected(
            fixture.run(&["work", "one", "worker", "implementer", "Other"]),
            "Conflicting active",
        );
        let view = fixture.view("two");
        let event = json!({
            "id":"client", "stage":view["stage"], "attempt":view["attempt"],
            "revision":view["revision"], "agent":"other", "action":"work", "role":"analyst", "result":"Inspect",
        }).to_string();
        let (mut waiting, mut stderr) =
            WaitingChild::start(&mut fixture.command(&["event", "two", &event, "--wait", "20"]));
        assert_eq!(fixture.view("two")["crew"], json!([]));
        passed(fixture.run(&["finish", "one", "worker", "Done"]));
        let status = waiting.0.wait().unwrap();
        let mut errors = String::new();
        stderr.read_to_string(&mut errors).unwrap();
        assert_eq!(status.code(), Some(0), "{errors}");
        assert_eq!(fixture.view("two")["crew"][0]["action"], "work");
    }

    #[test]
    fn reject_linked_local_queue_and_lock_files_before_writing() {
        let fixture = Fixture::new();
        for name in ["specialist-queue.json", "specialists.sqlite"] {
            let path = fixture.project.join(".work").join(name);
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("{error}"),
            }
            symlink("specialist-limit", &path).unwrap();
            rejected(fixture.work("one"), "regular local file");
            assert_eq!(
                fs::read_link(&path).unwrap(),
                PathBuf::from("specialist-limit")
            );
            fs::remove_file(path).unwrap();
        }
        passed(fixture.work("one"));
    }

    #[test]
    fn queued_event_ids_cannot_be_reused_by_other_client_actions() {
        let fixture = Fixture::new();
        passed(fixture.work("one"));
        let view = fixture.view("two");
        let emit = |action, agent| {
            fixture.run(&["event", "two", &json!({
            "id":"pending", "stage":view["stage"], "attempt":view["attempt"], "revision":view["revision"],
            "action":action,"agent":agent,"role":"implementer","result":"Edit",
        }).to_string()])
        };
        rejected(emit("work", "other"), "Queued");
        for action in ["block", "pass", "work"] {
            rejected(emit(action, "lead"), "Conflicting");
        }
    }

    #[test]
    fn a_withdrawn_waiter_cannot_claim_a_replacement_launch() {
        let fixture = Fixture::new();
        passed(fixture.work("one"));
        let (mut child, mut stderr) = WaitingChild::start(&mut fixture.command(&[
            "work",
            "two",
            "worker",
            "implementer",
            "Edit",
            "--wait",
            "20",
        ]));
        child.signal(libc::SIGSTOP);
        passed(fixture.run(&["cancel", "two", "worker", "Withdraw"]));
        passed(fixture.run(&["finish", "one", "worker", "Done"]));
        passed(fixture.work("two"));
        child.signal(libc::SIGCONT);
        let status = child.0.wait().unwrap();
        let mut errors = String::new();
        stderr.read_to_string(&mut errors).unwrap();
        assert_eq!(status.code(), Some(1), "{errors}");
        assert!(errors.contains("withdrawn or stale"), "{errors}");
    }

    #[test]
    fn a_queued_manual_request_loses_its_place_when_the_task_branch_changes() {
        let fixture = Fixture::new();
        fixture.git(&["init", "-b", "main"]);
        fixture.git(&["add", "."]);
        fixture.git(&["commit", "-m", "Fixture"]);
        passed(fixture.run(&["start", "four", "adaptive", "Fix typo", "--mode", "auto"]));
        passed(fixture.work("one"));
        rejected(fixture.work("four"), "Queued");
        fixture.git(&["-C", ".work/trees/four", "switch", "--detach"]);
        passed(fixture.run(&["finish", "one", "worker", "Done"]));
        passed(fixture.work("two"));
    }
}
