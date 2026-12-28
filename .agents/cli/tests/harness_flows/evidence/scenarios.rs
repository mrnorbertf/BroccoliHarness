use super::*;

mod scenario_evidence {
    use super::*;

    #[test]
    fn unrelated_results_stay_blocked() {
        let fixture = ScenarioProject::new(false);
        let graph: Value =
            serde_json::from_str(&read(&fixture.tree, "graphify-out/changes/demo/graph.json"))
                .unwrap();
        let links = graph
            .get("links")
            .unwrap_or(&graph["edges"])
            .as_array()
            .unwrap();
        for title in ["Case A", "Case B"] {
            let scenario = graph["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|node| node["label"] == title)
                .unwrap_or_else(|| panic!("missing Graphify scenario {title}"));
            assert!(
                links
                    .iter()
                    .any(|link| link["source"] == scenario["id"] && link["target"] == "proposal")
            );
        }

        fixture.put_cases(&["[other] Case A", "[demo] Unrelated"]);
        put(
            &fixture.tree,
            PROPOSAL_FILE,
            SCENARIO_PROPOSAL
                .split_once("### Scenario: Case B")
                .unwrap()
                .0,
        );
        fixture.reject(
            &["verify", "One scenario removed"],
            r"Changed proposal\.md|Scenario titles changed",
        );
        put(&fixture.tree, PROPOSAL_FILE, SCENARIO_PROPOSAL);
        fixture.reject(&["verify", "The suite exited successfully"], "Case A");
        matches(&fixture.report(), "Case B");
        matches(&fixture.report(), "Blocked");
        fixture.run(&["resume", "Retry with Case A covered"]);
        fixture.put_cases(&["[demo] Case A"]);
        fixture.reject(&["verify", "Case A executed", "--full"], "Case B");
        fixture.run(&["resume", "Retry with both cases covered"]);
        fixture.put_cases(BOTH);
        matches(
            &fixture.run(&["verify", "Both checks executed"]),
            "active deliver",
        );
        matches(&fixture.report(), "Web checks");
        fixture.put_cases(&["[demo] Case A"]);
        fixture.reject(&["pass", "Old evidence"], "Candidate changed");
        fixture.run(&["back", "verify", "Candidate changed"]);
        fixture.reject(&["verify", "Repeat checks on changed candidate"], "Case B");
        fixture.run(&["resume", "Restored Case B coverage"]);
        fixture.put_cases(BOTH);
        fixture.run(&["verify", "Both checks executed"]);
        let report = fixture.report();
        let name = Regex::new(r"graph-[0-9a-f]{16}\.json")
            .unwrap()
            .find(&report)
            .unwrap()
            .as_str();
        let path = format!(".work/reports/demo/{name}");
        let original: Value = serde_json::from_str(&read(&fixture.root, &path)).unwrap();
        fs::remove_file(fixture.root.join(&path)).unwrap();
        matches(&fixture.run(&["pass", "Delivery"]), "done deliver");
        let restored: Value = serde_json::from_str(&read(&fixture.root, &path)).unwrap();
        assert_eq!(restored, original);
    }

    #[test]
    fn manual_observation_is_visible() {
        let fixture = ScenarioProject::new(false);
        fixture.put_cases(&["[demo] Case A"]);
        fixture.reject(&["verify", "Inspected manually"], "Case B");
        fixture.run(&["resume", "Record the observation explicitly"]);
        let note = "Case B=Observed B in the local app";
        fixture.reject(&["verify", "Manual alone", "--manual", note], "Case B");
        fixture.run(&["resume", "Restore case B and retain the extra observation"]);
        fixture.put_cases(BOTH);
        matches(
            &fixture.run(&["verify", "Case A executed", "--manual", note]),
            "active deliver",
        );
        let report = fixture.report();
        for pattern in ["(?i)manual", "Observed B in the local app", "Web checks"] {
            matches(&report, pattern);
        }
        matches(&fixture.run(&["pass", "Delivery"]), "done deliver");
    }
}

mod solo_overhead {
    use super::*;

    #[test]
    fn compact_solo_keeps_evidence_and_recovery() {
        let fixture = ScenarioProject::new(true);
        fixture.run(&["block", "Interrupted"]);
        let blocked = fixture.run(&["status"]);
        matches(&blocked, "Case B");
        matches(&blocked, "workflow resume demo");
        fixture.run(&["resume", "Continue"]);
        put(
            &fixture.tree,
            PROPOSAL_FILE,
            SCENARIO_PROPOSAL
                .split_once("### Scenario: Case B")
                .unwrap()
                .0,
        );
        fixture.reject(&["pass", "Lost B"], "Scenario titles changed");
        put(&fixture.tree, PROPOSAL_FILE, SCENARIO_PROPOSAL);
        fixture.put_cases(&["[demo] Case A"]);
        fixture.run(&["pass", "Implemented"]);
        fixture.reject(&["verify", "Incomplete"], "Case B");
        fixture.run(&["resume", "Covered both"]);
        fixture.put_cases(BOTH);
        fixture.run(&["verify", "Both green"]);
        fixture.put_cases(&["[demo] Case A"]);
        fixture.reject(&["pass", "Stale"], "Candidate changed");
        fixture.put_cases(BOTH);
        matches(&fixture.run(&["pass", "Deliver"]), "done deliver");
        assert!(
            !Regex::new(r"action: (work|finish)")
                .unwrap()
                .is_match(&fixture.run(&["status"]))
        );
    }
}
