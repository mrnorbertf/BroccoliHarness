# Deliver the result

[lead](../../../.codex/agents/lead.toml) owns `deliver`.

**Inputs** — Verified candidate, diff, evidence, and open questions.

Confirm revision, criteria, and evidence. Prepare the handoff. For a release, include the [release assessment](../../../.codex/agents/release.toml) covering readiness, invariants, stop signal, and post-rollback checks. Check the runbook. Publication requires separate authorization.

Include the local [workflow report](../../../docs/harness.md#workflow-reports) in the handoff. Check the refreshed report after the last pass.

**Exit** — Record actual result, risks, outstanding work, and next action. After the last pass, the lead [syncs and archives](../../../docs/harness.md#closing-openspec) the accepted OpenSpec change with completed tasks and repeats checks for changed inputs.
