use super::*;

#[test]
fn artifact_cli_validates_completed_documents_and_reports_missing_graphify() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path();
    run(root, &["artifacts", "init", "home", "--ui"], 0);
    run(root, &["artifacts", "init", "home"], 1);
    run(root, &["artifacts", "validate"], 1);

    put(
        root,
        "changes/home/proposal.md",
        "## Goal\nHome\n## Why\nContinuity\n## Approach\nNew route\n### Scenario: Keyboard\nUse Tab.",
    );
    put(
        root,
        "changes/home/design.md",
        "[Proposal](proposal.md)\nUse the router.",
    );
    put(
        root,
        "changes/home/ux.md",
        "[Proposal](proposal.md) [Design](design.md)\nKeep focus visible.",
    );
    run(root, &["artifacts", "validate"], 0);

    let failure = checked(
        Command::new(crate::common::binary())
            .current_dir(root)
            .env("GRAPHIFY_PYTHON", root.join("not-installed"))
            .args(["artifacts", "graph", "home"]),
        1,
    );
    matches(&failure, "Graphify failed");
}
