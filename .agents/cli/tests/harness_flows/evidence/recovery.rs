use super::*;

mod qa_evidence_recovery {
    use super::*;

    #[test]
    fn qa_handoff_reports_current_criterion_evidence_and_gaps() {
        let fixture = ScenarioProject::new(true);
        fixture.put_cases(BOTH);
        assert_eq!(
            fixture.qa()["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["source"].clone())
                .collect::<Vec<_>>(),
            [json!("gap"), json!("gap")]
        );
        fixture.run(&["focused"]);
        fixture.run(&["pass", "Implemented"]);
        matches(
            fixture.qa()["rows"][0]["check"].as_str().unwrap(),
            r"Web checks · \[demo\] Case A",
        );
        fixture.run(&["back", "verify", "New attempt"]);
        fixture.run(&["observe", "Case B", "Visible in browser"]);
        fixture.run(&["work", "lead", "qa", "Private notes"]);
        fixture.run(&["finish", "lead", "APPROVED .work/secret"]);
        let view = fixture.qa();
        assert_eq!(view["rows"][1]["source"], "lead");
        assert!(
            !Regex::new("APPROVED|secret|Private")
                .unwrap()
                .is_match(&view.to_string())
        );
        fixture.run(&["focused"]);
        assert_eq!(fixture.qa()["rows"][0]["source"], "focused");
        fixture.put_cases(&[]);
        assert!(fixture.qa()["rows"][0]["observation"].is_null());
        fixture.invoke(&["focused"], 1);
        fixture.put_cases(BOTH);
        assert_eq!(fixture.qa()["rows"][0]["source"], "gap");
    }

    #[test]
    fn missing_evidence_reopens_verification_on_the_same_task() {
        let fixture = ScenarioProject::new(true);
        fixture.run(&["pass", "Implemented"]);
        fixture.put_cases(BOTH);
        let review = || {
            fixture.run(&["work", "peer", "reviewer", "Review current candidate"]);
            fixture.run(&["finish", "peer", "Looks good"]);
        };
        let first = fixture.qa();
        fixture.run(&["work", "lead", "qa", "Ongoing"]);
        fixture.reject(
            &["back", "verify", "Missing", "--missing", "Case B"],
            "Close all assignments",
        );
        fixture.run(&["cancel", "lead", "Stopped"]);
        fixture.run(&["back", "verify", "Missing result", "--missing", "Case B"]);
        let next = fixture.qa();
        assert_eq!(next["revision"], first["revision"]);
        assert!(next["attempt"].as_u64().unwrap() > first["attempt"].as_u64().unwrap());
        review();
        fixture.run(&["back", "verify", "Repeat", "--missing", "Case A"]);
        fixture.reject(&["verify", "Repeat", "--full"], "reviewer");
        review();
        fixture.reject(&["verify", "Focused"], "--full");
        fixture.run(&["verify", "Checked", "--full"]);
        fixture.put_cases(&["[demo] Case B", "[demo] Case A"]);
        fixture.reject(&["pass", "Stale"], "Candidate changed");
        fixture.run(&["back", "verify", "Candidate changed"]);
        fixture.reject(&["verify", "Repeat", "--full"], "reviewer");
        review();
        fixture.run(&["verify", "Checked", "--full"]);
        matches(&fixture.run(&["pass", "Delivered"]), "done deliver");
    }
}

#[test]
fn defect_recovery_requires_a_changed_candidate_and_fresh_verification_after_another_return() {
    let fixture = ScenarioProject::new(true);
    fixture.put_cases(&["[demo] Case A"]);
    fixture.run(&["pass", "Implemented"]);
    fixture.reject(
        &["back", "verify", "Failure", "--defect", "Case B"],
        "--defect",
    );
    fixture.run(&["back", "implement", "Failure", "--defect", "Case B"]);
    fixture.run(&["pass", "No fix"]);
    fixture.run(&["back", "verify", "Another gap", "--missing", "Case A"]);
    fixture.reject(
        &["verify", "Still broken", "--full"],
        "Fix the verified defect",
    );
    fixture.put_cases(&["[demo] Case B"]);
    fixture.run(&["back", "verify", "Recheck", "--missing", "Case B"]);
    fixture.put_cases(&["[demo] Case A"]);
    fixture.reject(&["verify", "Pending", "--full"], "Fix the verified defect");
    fixture.put_cases(BOTH);
    fixture.run(&["work", "peer", "reviewer", "Inspect fix"]);
    fixture.run(&["finish", "peer", "Checked"]);
    fixture.run(&["verify", "Fixed", "--full"]);
    fixture.run(&["back", "deliver", "Reconsider"]);
    fixture.reject(&["pass", "Stale"], "fresh independent review");
}
