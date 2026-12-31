use super::*;
mod accepted_result_cost {
    use super::*;
    fn plain(kind: &str) -> V {
        let t = tempdir().unwrap();
        let root = t.path();
        put(root, "grader.mjs", include_str!("fixtures/grader.mjs"));
        exec(root, "model", include_str!("fixtures/plain.cjs"));
        let out = checked(
            Command::new("node")
                .current_dir(repo())
                .arg("scripts/plain-evals.mjs")
                .arg(root.join("grader.mjs"))
                .arg("item")
                .env_remove("NODE_TEST_CONTEXT")
                .env("KIND", kind)
                .env("CODEX_APP_RUNTIME_CLI_PATH", root.join("model")),
            0,
        );
        serde_json::from_str(&out).unwrap()
    }
    #[test]
    fn plain_codex_uses_the_matching_isolated_task_and_hidden_checks() {
        let row = plain("fixed");
        let retry = plain("retry");
        assert_eq!(row["status"], "done", "{row}");
        assert_eq!(row["mode"], "plain");
        assert_eq!(row["model"], "gpt-6.3-astra");
        assert_eq!(row["effort"], "low");
        assert_eq!(row["sessions"].as_array().unwrap().len(), 1);
        assert_eq!(row["checks"], json!({"baseline":1,"passed":1}));
        assert_eq!(retry["status"], "done", "{retry}");
        for key in ["input", "prompt", "grader"] {
            let hash = row[key].as_str().unwrap();
            assert_eq!(hash.len(), 64);
            assert!(
                hash.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
            assert_eq!(retry[key], hash);
        }
        assert_eq!(
            retry["sessions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["uncached"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [3, 3]
        );
        assert!(!retry.to_string().contains("private"));
    }
    #[test]
    fn invalid_evidence_caps_corrections() {
        for (kind, n) in [
            ("green", 0),
            ("invalid", 1),
            ("link", 1),
            ("hardlink", 1),
            ("broken", 2),
        ] {
            let row = plain(kind);
            assert_eq!(row["status"], "failed", "{kind}");
            assert_eq!(row["sessions"].as_array().unwrap().len(), n);
            assert_ne!(row["checks"]["passed"], 1);
        }
    }
}
mod product_outcomes {
    use super::*;
    fn attempt(id: &str) -> V {
        let pass = json!({"candidate":"fix","status":"pass"});
        json!({"id":id,"candidate":"fix","elapsedSeconds":10,"developerSeconds":2,"usage":[{"model":"gpt-6.3-astra","input":1000000,"cached":500000,"output":0}],"evidence":{"heldOut":pass,"review":pass,"ci":pass}})
    }
    fn cohort(task: &str) -> Vec<V> {
        ["plain","solo","auto","team"].into_iter().map(|arm|json!({"task":task,"repetition":1,"arm":arm,"source":"source","brief":"brief","protocol":"protocol","workflow":(arm!="plain").then_some("verified"),"attempts":[attempt(&format!("{task}-{arm}"))]})).collect()
    }
    fn outcomes(rows: Vec<V>) -> V {
        js(
            "const {productOutcomes}=await import('./scripts/product-outcomes.mjs');try{return productOutcomes(input)}catch(e){return e.message}",
            json!(rows),
        )
    }
    #[test]
    fn accept_a_matched_candidate_only_with_complete_independent_evidence() {
        let mut rows = cohort("pilot");
        rows[1]["attempts"][0]["evidence"]["ci"] = V::Null;
        rows[2]["attempts"][0]["evidence"]["review"]["candidate"] = json!("stale");
        rows[3]["attempts"][0]["evidence"] =
            json!({"heldOut":{"candidate":"fix","status":"fail"},"review":null,"ci":null});
        let result = outcomes(rows);
        let arms = result["cases"][0]["arms"].as_array().unwrap();
        assert_eq!(
            arms.iter()
                .map(|v| v["outcome"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["accepted", "incomplete", "incomplete", "rejected"]
        );
        assert_eq!(arms[1]["workflow"], "verified");
    }
    #[test]
    fn reject_invalid_or_unmatched_comparison_runs() {
        for i in 0..10 {
            let mut bad = cohort("bad");
            match i {
                0 => {
                    bad.pop();
                }
                1 => bad.push(bad[0].clone()),
                2 => bad[3]["arm"] = json!("other"),
                3 => bad[3]["source"] = json!("other"),
                4 => bad[3]["protocol"] = json!("other"),
                5 => bad[3]["attempts"][0]["id"] = bad[0]["attempts"][0]["id"].clone(),
                6 => bad[3]["attempts"][0]["developerSeconds"] = json!(-1),
                7 => bad[3]["attempts"][0]["usage"][0]["cached"] = json!(1_000_001),
                8 => bad[3]["attempts"][0]["evidence"]["ci"]["status"] = json!("maybe"),
                _ => {
                    bad[3]["attempts"][0]["evidence"]
                        .as_object_mut()
                        .unwrap()
                        .remove("ci");
                }
            }
            bad.extend(cohort("good"));
            let out = outcomes(bad);
            assert_eq!(out["cases"].as_array().unwrap().len(), 1);
            assert_eq!(out["cases"][0]["task"], "good");
            assert_eq!(out["excluded"].as_array().unwrap().len(), 1);
        }
        assert!(
            outcomes(vec![V::Null])
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains("identity")
        );
    }
    #[test]
    fn report_cost_and_elapsed_time_per_accepted_result() {
        let mut rows = cohort("first");
        rows.extend(cohort("second"));
        let mut retry = attempt("retry");
        retry["candidate"] = V::Null;
        retry["evidence"] = json!({"heldOut":null,"review":null,"ci":null});
        rows[0]["attempts"].as_array_mut().unwrap().insert(0, retry);
        rows[4]["attempts"][0]["evidence"]["review"] = V::Null;
        rows[1]["attempts"][0]["usage"] = V::Null;
        rows[2]["attempts"][0]["elapsedSeconds"] = V::Null;
        for i in [3, 7] {
            rows[i]["attempts"][0]["evidence"]["ci"] = V::Null
        }
        let result = outcomes(rows);
        let a = &result["arms"];
        for (key, n) in [
            ("attempts", 3),
            ("accepted", 1),
            ("elapsedSecondsPerAccepted", 30),
            ("estimatedCreditsPerAccepted", 315),
            ("developerSeconds", 6),
        ] {
            assert_eq!(a[0][key], n)
        }
        for (i, key) in [
            (1, "estimatedCreditsPerAccepted"),
            (2, "elapsedSecondsPerAccepted"),
            (3, "estimatedCreditsPerAccepted"),
            (3, "elapsedSecondsPerAccepted"),
        ] {
            assert_eq!(a[i].get(key), Some(&V::Null))
        }
    }
}
#[test]
fn sensitive_titles_are_not_published() {
    let state = json!({"change":"demo","stage":"verify","scenarios":["Reset password","Expire token"],"history":[]});
    let result = js(
        r#"const {qaHandoff,recover}=await import('./.agents/scripts/qa.mjs');
 const probe=title=>{try{return recover(input,"a","verify",["Reason","--missing",title])}catch{return "rejected"}};
 const rows=input.scenarios.map(title=>recover(input,"a","implement",["Reason","--defect",title]).criterion);
 const data=[rows,qaHandoff(input,"a").omitted,probe("Unknown")];input.scenarios=[];return [...data,probe(".work/private")]"#,
        state,
    );
    assert_eq!(
        result,
        json!([
            ["Reset password", "Expire token"],
            2,
            "rejected",
            "rejected"
        ])
    );
}
fn recovery(options: V) -> V {
    js(
        r#"const {runRecovery}=await import('./tests/fixtures/mode-recovery.mjs');
 const cleanup=[];try{return runRecovery({after:fn=>cleanup.push(fn)},input)}finally{for(const fn of cleanup)fn()}"#,
        options,
    )
}
mod team_stage_cost {
    use super::*;
    const MODEL: &str = include_str!("fixtures/team.cjs");
    #[test]
    fn team_collects_trusted_gaps_before_dispatching_verification() {
        let mut row = recovery(json!({"scope":"api","teamPrecheck":true,"model":MODEL}));
        assert_eq!(row["status"], "done", "{row}");
        assert!(row.get("recovery").is_none());
        assert_eq!(row["precheckRevision"], row["revision"]);
        let mut roles: Vec<_> = row["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["stage"] == "verify")
            .map(|s| s["role"].as_str().unwrap())
            .collect();
        roles.sort();
        assert_eq!(roles, ["contract", "qa", "reviewer"]);
        let accepted = |r: V| {
            js(
                "const {withControls}=await import('./tests/fixtures/mode-recovery.mjs');return withControls(input).attempts.at(-1).accepted",
                r,
            )
        };
        assert_eq!(accepted(row.clone()), true);
        for key in ["required", "sessions"] {
            row[key]
                .as_array_mut()
                .unwrap()
                .retain(|s| s["role"] != "reviewer")
        }
        assert_eq!(accepted(row), false);
    }
    #[test]
    fn invalid_evidence_cannot_override_a_decline() {
        let row = recovery(
            json!({"teamPrecheck":true,"model":MODEL,"updates":[{"criterion":"Reset clears the counter","check":"Reset","source":"counter.test","observation":"Observed zero","extra":true}]}),
        );
        assert_eq!(row["status"], "failed");
        assert_eq!(row["reason"], "verify-qa-declined");
        assert_eq!(row["observations"][0].get("observation"), Some(&V::Null));
        assert!(row["precheckRevision"].is_string());
        assert!(row.get("recovery").is_none());
    }
    #[test]
    fn precheck_needs_complete_recovery_policy() {
        let opts = [
            &["--recover"][..],
            &["--criteria", "criteria.json"],
            &["--probe", "probe.mjs"],
        ];
        for skip in 0..3 {
            let mut c = Command::new("node");
            c.current_dir(repo()).args([
                "scripts/mode-evals.mjs",
                "fixture.mjs",
                "counter",
                "team",
                "--team-precheck",
            ]);
            for (i, v) in opts.iter().enumerate() {
                if i != skip {
                    c.args(*v);
                }
            }
            checked(&mut c, 1);
        }
    }
}
mod diagnosis_design_cost {
    use super::*;
    #[test]
    fn live_planning_reuses_scoped_evidence_without_skipping_owners() {
        let pm = "gpt-6.2-sol";
        let row = recovery(
            json!({"planningModel":pm,"teamPrecheck":true,"model":include_str!("fixtures/planning.cjs")}),
        );
        assert_eq!(row["status"], "done", "{row}");
        assert_eq!(row["planningModel"], pm);
        assert_eq!(row["sessions"][1]["context"]["diagnosisReused"], true);
        let model = "gpt-6.3-astra";
        assert_eq!(row["model"], model);
        let sessions = row["sessions"].as_array().unwrap();
        for (i, role) in ["implementer", "architect"].iter().enumerate() {
            assert_eq!(sessions[i]["role"], *role);
            assert_eq!(sessions[i]["model"], pm)
        }
        assert!(sessions[2..].iter().all(|v| v["model"] == model));
        assert_eq!(row["recovery"]["failed"]["sessions"][0]["model"], model);
        let results = js(
            r#"const {withControls}=await import('./tests/fixtures/mode-recovery.mjs');
 const {report,validSessionModels,model}=await import('./scripts/mode-evals.mjs');
 const {attempts}=withControls(input);delete attempts[0].planningModel;
 const valid=[];for(const s of [...input.sessions,...input.recovery.failed.sessions]){
 const original=s.model;s.model=original===model?input.planningModel:model;valid.push(validSessionModels(input));delete s.model;valid.push(validSessionModels(input));s.model=original}
 return [attempts.at(-1).accepted,report(attempts).attempts.map(x=>x.comparable),valid]"#,
            row,
        );
        assert_eq!(results[0], true);
        for key in [1, 2] {
            let v = results[key].as_array().unwrap();
            assert!(!v.is_empty() && v.iter().all(|s| s == false));
        }
    }
    #[test]
    fn unscoped_or_stale_findings_need_normal_inputs() {
        let tmp = tempdir().unwrap();
        put(tmp.path(), "counter.js", "broken");
        let data = js(
            r#"const {diagnosisContext}=await import('./scripts/mode-evals.mjs');
 const cache=diagnosisContext(input.root,{files:['counter.js'],scope:'web'},'Task');
 const outputs=input.notes.map(note=>{cache.remember(note,'base');return cache.design({},'base')});
 cache.remember(input.witness,'base');outputs.push(cache.design({},'changed'),cache.design({},'base'));
 (await import('node:fs')).writeFileSync(input.root+'/counter.js','fixed');
 return [...outputs,cache.design({},'base')]"#,
            json!({"root":tmp.path(),"notes":["ok","other.js:1 | two -> zero","counter.js:2 | two -> zero","counter.js:1 | two"],"witness":"counter.js:1 | two -> zero"}),
        );
        assert_eq!(data.as_array().unwrap().len(), 7);
        for i in [0, 1, 2, 3, 4, 6] {
            assert!(data[i].is_null())
        }
        assert!(data[5].as_str().unwrap().contains("two -> zero"));
    }
}
mod pilot_workflow {
    use super::*;
    #[test]
    fn paired_inputs_and_independent_acceptance_controls() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("pairs");
        checked(
            Command::new("node")
                .current_dir(repo())
                .arg("tests/pilot/prepare.mjs")
                .arg(&root),
            0,
        );
        let items = js(
            "const {scale}=await import('./tests/pilot/scale.mjs');const {trials}=await import('./tests/pilot/inputs.mjs');return Object.entries({...trials,...scale}).map(([id,item])=>[id,item.title,Object.hasOwn(scale,id)])",
            V::Null,
        );
        assert!(!items.as_array().unwrap().is_empty());
        for entry in items.as_array().unwrap() {
            let id = entry[0].as_str().unwrap();
            let title = entry[1].as_str().unwrap();
            let script = if entry[2] == true {
                "tests/pilot/grade-scale.mjs"
            } else {
                "tests/pilot/grade.mjs"
            };
            let grade = |file: &Path, n| {
                checked(
                    Command::new("node")
                        .current_dir(repo())
                        .args([script, id])
                        .arg(file),
                    n,
                )
            };
            grade(
                &repo().join(".agents/cli/tests/project_contracts/fixtures/control.mjs"),
                0,
            );
            assert!(
                grade(&root.join(format!("{id}-cold-plain/library.mjs")), 1)
                    .contains("AssertionError")
            );
            for phase in ["cold", "resume"] {
                let plain = root.join(format!("{id}-{phase}-plain"));
                let solo = root.join(format!("{id}-{phase}-solo"));
                for file in [
                    "TASK.md",
                    "library.mjs",
                    "tests/smoke.test.mjs",
                    "tests/started.test.mjs",
                ] {
                    if phase == "cold" && file.contains("started") {
                        continue;
                    }
                    assert_eq!(read(&plain, file), read(&solo, file));
                }
                assert!(!plain.join("AGENTS.md").exists());
                if phase == "cold" {
                    assert!(!solo.join(format!(".work/{id}.yaml")).exists());
                    continue;
                }
                let out = checked(
                    Command::new("node")
                        .current_dir(&plain)
                        .env_remove("NODE_TEST_CONTEXT")
                        .args(["--test", "--test-reporter=spec", "tests/started.test.mjs"]),
                    1,
                );
                assert!(out.contains(&format!("✖ [{id}] {title}")), "{out}");
                let s = state(&solo, id);
                assert_eq!(s["mode"], "solo");
                assert_eq!(s["stage"], "implement");
                assert_eq!(s["status"], "blocked");
                assert_eq!(s["scenarios"], json!([title]));
            }
        }
    }
}
mod real_world_baseline {
    use super::*;
    fn report(r: &Path, usage: bool) -> V {
        let mut cmd = Command::new("node");
        cmd.current_dir(repo())
            .arg("scripts/real-world-baseline.mjs")
            .arg(r);
        if usage {
            cmd.arg("--usage").arg(r.join("private-usage.json"));
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(
            !["secret", "private", "1970"]
                .iter()
                .any(|s| text.contains(s))
        );
        serde_json::from_str::<V>(&text).unwrap()["cohorts"][0].take()
    }
    #[test]
    fn aggregate_workflow_timing_and_evidence_without_private_identifiers() {
        let t = tempdir().unwrap();
        let r = t.path();
        let files = [
            (
                ".work/private-task.yaml",
                include_str!("fixtures/private.yaml"),
            ),
            (
                ".work/feedback.jsonl",
                r#"{"source":"explicit","task":"private-task","stage":"verify","pattern":"private-pattern","category":"correction","observation":"private note","at":"1970-01-01T00:01:01.000Z"}
"#,
            ),
            (
                "private-usage.json",
                r#"{"inputTokens":10,"costUsd":0.01,"secret":"secret-token"}"#,
            ),
        ];
        for (p, body) in files {
            put(r, p, body)
        }
        let row = report(r, true);
        assert_eq!(
            row["time"],
            json!({"elapsedMs":70000,"blockedMs":20000,"verificationMs":2000,"otherMs":48000,"timedTasks":1,"reportedVerificationMs":2000,"timedVerificationRuns":1,"unallocatedVerificationMs":0})
        );
        for (key, n) in [
            ("work", 2),
            ("finish", 2),
            ("leadWork", 1),
            ("leadFinish", 1),
            ("returns", 1),
        ] {
            assert_eq!(row["activity"][key], n)
        }
        assert_eq!(row["evidence"]["failedSteps"], 1);
        assert_eq!(row["tasks"]["doneWithRecordedReviewer"], 1);
        assert_eq!(
            row["references"],
            json!({"skillMentions":1,"guideMentions":1,"externalMentions":1})
        );
        assert_eq!(row["feedback"]["correction"], 1);
        assert_eq!(
            row["usage"],
            json!({"inputTokens":10,"outputTokens":null,"costUsd":0.01})
        );
        for (p, body) in files {
            assert_eq!(read(r, p), body)
        }
    }
    #[test]
    fn show_gaps_in_baseline_coverage() {
        let t = tempdir().unwrap();
        let r = t.path();
        put(r,".work/private-task.yaml",&json!({"version":1,"change":"private-task","history":[{"at":"1970-01-01T00:00:00.000Z","action":"start","status":"active"},{"at":"1970-01-01T00:00:10.000Z","action":"verify","status":"active"},{"at":"bad","action":"work","status":"active"}]}).to_string());
        let row = report(r, false);
        assert_eq!(row["time"]["timedTasks"], 0);
        assert_eq!(row["evidence"]["attempts"], 1);
        for k in ["elapsedMs", "reportedVerificationMs"] {
            assert_eq!(row["time"].get(k), Some(&V::Null))
        }
        assert_eq!(row.get("feedback"), Some(&V::Null));
        assert_eq!(
            row["usage"],
            json!({"inputTokens":null,"outputTokens":null,"costUsd":null})
        );
        assert!(
            !checked(
                Command::new("node")
                    .current_dir(repo())
                    .arg("scripts/real-world-baseline.mjs")
                    .arg(r.join("private-missing-path")),
                1
            )
            .contains("private")
        );
    }
}

mod verification_feedback {
    use super::*;

    const REVISION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn event(second: u8, action: &str, status: &str) -> V {
        json!({
            "at": format!("1970-01-01T00:00:{second:02}.000Z"),
            "action": action,
            "status": status,
            "revision": REVISION
        })
    }

    fn attempt(second: u8, action: &str, status: &str, duration: u16) -> V {
        let mut row = event(second, action, status);
        row["verification"] = json!({
            "level": "full",
            "reason": "private verification details",
            "durationMs": duration,
            "steps": []
        });
        row
    }

    fn note(second: u8, text: &str) -> V {
        let mut row = event(second, "resume", "active");
        row["result"] = json!(text);
        row
    }

    fn checkpoint(root: &Path, task: &str, history: &[V]) {
        let state = json!({"version": 1, "change": task, "history": history});
        put(root, &format!(".work/{task}.yaml"), &state.to_string());
    }

    fn report(root: &Path) -> V {
        let data = checked(
            Command::new("node")
                .current_dir(repo())
                .arg("scripts/real-world-baseline.mjs")
                .arg(root),
            0,
        );
        for value in ["private", "secret", "1970", REVISION] {
            assert!(!data.contains(value), "{data}");
        }
        serde_json::from_str::<V>(&data).unwrap()["cohorts"][0]["verificationFeedback"].take()
    }

    #[test]
    fn trace_recoveries() {
        let root = tempdir().unwrap();
        checkpoint(
            root.path(),
            "private-task",
            &[
                event(0, "start", "active"),
                attempt(1, "verify", "blocked", 100),
                note(2, "[cause:test] private failure details"),
                attempt(3, "integration", "active", 100),
                attempt(4, "verify", "active", 100),
                attempt(5, "verify", "blocked", 100),
                note(6, "[cause:test] secret recovery details"),
                attempt(7, "verify", "active", 100),
                attempt(8, "integration", "blocked", 100),
                note(9, "private test failure speculation"),
            ],
        );
        let row = report(root.path());
        let failures = row["failures"].as_array().unwrap();
        assert_eq!(failures.len(), 3, "{row}");
        for (failure, (attempt, recovery, cause, kind)) in failures.iter().zip([
            (1, json!(3), "test", "verify"),
            (4, json!(5), "test", "verify"),
            (6, V::Null, "unknown", "integration"),
        ]) {
            assert_eq!(failure["attempt"], attempt, "{failure}");
            assert_eq!(failure.get("recovery"), Some(&recovery), "{failure}");
            assert_eq!(failure["cause"], cause, "{failure}");
            assert_eq!(failure["kind"], kind, "{failure}");
        }
        let cases = row["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 1, "{row}");
        assert_eq!(cases[0]["cause"], "test");
        assert_eq!(cases[0]["attempts"], json!([1, 4]));
        assert!(cases[0]["check"].as_str().is_some_and(|s| !s.is_empty()));
    }

    #[test]
    fn measure_retries() {
        let legacy = tempdir().unwrap();
        for (at, expected) in [(3, json!(6000)), (9, json!(6000)), (12, V::Null)] {
            let delivery = if at == 12 { 20 } else { 10 };
            checkpoint(
                legacy.path(),
                "private-clock",
                &[
                    event(0, "start", "active"),
                    attempt(2, "verify", "blocked", 500),
                    note(3, "private retry"),
                    attempt(at, "verify", "active", 6000),
                    event(delivery, "pass", "done"),
                ],
            );
            assert_eq!(report(legacy.path())["retryMsPerAccepted"], expected);
        }

        let root = tempdir().unwrap();
        let mut recovered = attempt(7, "verify", "active", 4000);
        recovered["sharedFrom"] = json!("secret-sibling");
        recovered["verification"]["sourceDurationMs"] = json!(90_000);
        recovered["verification"]["steps"] = json!([
            {"name":"private step","status":"reused","durationMs":90_000},
            {"name":"private peer step","status":"passed","durationMs":4_000}
        ]);
        checkpoint(
            root.path(),
            "private-first",
            &[
                event(0, "start", "active"),
                attempt(1, "verify", "blocked", 1_000),
                note(2, "private retry"),
                attempt(3, "verify", "blocked", 3_000),
                note(6, "private recovery"),
                attempt(6, "verify", "active", 4_000),
                event(12, "pass", "done"),
            ],
        );
        let mut second = [
            event(4, "start", "active"),
            attempt(5, "verify", "blocked", 1_000),
            note(6, "private retry"),
            recovered,
            event(16, "pass", "done"),
        ];
        checkpoint(root.path(), "private-second", &second);
        let row = report(root.path());
        assert_eq!(row["accepted"], 2, "{row}");
        assert_eq!(row["retries"], 3);
        assert_eq!(row["elapsedMsPerAccepted"], 8_000);
        assert_eq!(row["retryMsPerAccepted"], 4_000);

        second[3]["verification"]["durationMs"] = V::Null;
        checkpoint(root.path(), "private-second", &second);
        let row = report(root.path());
        assert_eq!(row["accepted"], 2, "{row}");
        assert_eq!(row["elapsedMsPerAccepted"], 8_000);
        assert_eq!(row.get("retryMsPerAccepted"), Some(&V::Null));

        second[0]["at"] = json!("bad");
        checkpoint(root.path(), "private-second", &second);
        let row = report(root.path());
        assert_eq!(row["accepted"], 2, "{row}");
        assert_eq!(row.get("elapsedMsPerAccepted"), Some(&V::Null));
        assert_eq!(row.get("retryMsPerAccepted"), Some(&V::Null));
    }
}
