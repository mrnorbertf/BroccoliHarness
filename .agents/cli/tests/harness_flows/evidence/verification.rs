use super::*;

mod adaptive_execution {
    use super::*;

    #[test]
    fn verification_retry_reuses_eligible_successful_checks() {
        let (temp, root) = project();
        let bin = temp.path().join("bin");
        let log = temp.path().join("checks.log");
        let failure = temp.path().join("fail-focused");
        let path = env_path(&bin);
        for tool in ["cargo", "rustc"] {
            script(
                &bin,
                tool,
                "[ \"$1\" = --version ] || exit 2\necho '1.98.0'",
            );
        }
        script(
            &bin,
            "pnpm",
            &format!(
                r#"case "$1" in
  --version) echo '11.25.0';;
  install) [ "$2" = --frozen-lockfile ];;
  check:ci) printf 'full\n' >> "$FIXTURE_LOG"
    printf '%s\n' '{}' >> "$BROCCOLI_CHECK_TIMINGS_FILE";;
  artifacts:validate) echo artifacts >> "$FIXTURE_LOG"; [ ! -f "$FIXTURE_FAIL_FOCUSED" ];;
  roadmap) echo roadmap >> "$FIXTURE_LOG"; sleep 0.3;;
  *) exit 2;;
esac"#,
                timing_rows(true)
            ),
        );
        put(temp.path(), "checks.log", "");
        baseline(&root);
        let id = "verify-docs";
        let run = |action, rest: &[&str], status| {
            checked(
                Command::new(crate::common::binary())
                    .current_dir(&root)
                    .env("PATH", &path)
                    .env("FIXTURE_LOG", &log)
                    .env("FIXTURE_FAIL_FOCUSED", &failure)
                    .env("npm_lifecycle_script", "pnpm workflow focused")
                    .env("FIXTURE_RUNTIME", "base")
                    .args(["workflow", action, id])
                    .args(rest),
                status,
            );
        };
        let last = || -> Value {
            state(&root, id)["history"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .clone()
        };
        let traces = || {
            fs::read_to_string(&log)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        run(
            "start",
            &["bugfix", "Fix documentation", "--mode", "solo"],
            0,
        );
        let task = root.join(".work/trees").join(id);
        let file = "docs/verification-fixture.md";
        put(&task, file, "first\n");
        git(&task, &["add", file]);
        git(&task, &["commit", "-m", "Update fixture documentation"]);
        for note in ["Diagnosis", "Design", "Implementation"] {
            run("pass", &[note], 0);
        }
        fs::write(&failure, "").unwrap();
        run("verify", &["Fail Artifacts"], 1);
        let cold = last();
        run("resume", &["Retry failed lane"], 0);
        run("verify", &["Fail again"], 1);
        let retry = last();
        eprintln!(
            "Cold {} ms, failed retry {} ms",
            cold["verification"]["durationMs"], retry["verification"]["durationMs"]
        );
        let mut trace = traces();
        trace.sort();
        assert_eq!(trace, ["artifacts", "artifacts", "roadmap"]);
        let reused = step(&retry, "Roadmap");
        assert_eq!(reused["status"], "reused");
        assert_eq!(reused["sourceEvidence"], cold["evidence"]);
        put(
            &root,
            &format!(
                ".work/reports/{id}/{}/changed",
                cold["evidence"].as_str().unwrap()
            ),
            "changed",
        );
        let roadmap_runs = || {
            traces()
                .iter()
                .filter(|line| line.as_str() == "roadmap")
                .count()
        };
        run("resume", &["Evidence changed"], 0);
        run("verify", &["Refresh all checks"], 1);
        assert_eq!(roadmap_runs(), 2);
        fs::remove_file(&failure).unwrap();
        run("resume", &["Retry recovered lane"], 0);
        run("verify", &["Pass remaining checks"], 0);
        assert_eq!(roadmap_runs(), 2);
        assert_eq!(step(&last(), "Artifacts")["status"], "passed");
    }

    fn step<'a>(event: &'a Value, name: &str) -> &'a Value {
        event["verification"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["name"] == name)
            .unwrap()
    }
}
