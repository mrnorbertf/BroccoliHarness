# Deliver the result

[lead](../../../.codex/agents/lead.toml) owns `deliver`.

**Inputs** — Verified candidate, diff, evidence, and open questions.

Confirm revision, criteria, and evidence. Prepare the handoff. For a release, include the [release assessment](../../../.codex/agents/release.toml) covering readiness, invariants, stop signal, and post-rollback checks. Check the runbook. Publication requires separate authorization.

Include the local [workflow report](../../../docs/harness.md#workflow-reports) in the handoff. Check the refreshed report after the last pass.

**Exit** — Record actual result, risks, outstanding work, and next action. Link the [accepted artifacts](../../../docs/harness.md#linked-artifacts) and evidence in the handoff. Keep the documents at their original paths. If inputs changed, return to the owning stage and repeat affected checks.
