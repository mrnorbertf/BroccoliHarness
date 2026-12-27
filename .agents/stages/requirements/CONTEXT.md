# Define requirements

[analyst](../../../.codex/agents/analyst.toml) owns `requirements`.

**Inputs** — Discovery results, current behavior, and user scenario.

Define scope, non-goals, success, failure, and compatibility. For material changes draft `changes/ID/proposal.md` with `## Goal`, `## Why` and `## Approach`. Say who needs the change, why it matters and why this approach fits. Include user stories or precise behavioral rules as useful. Give each acceptance example a unique `### Scenario: title` and describe the expected result.

For writes distinguish failure before dispatch from a lost response after commit. The analyst returns the draft and the lead saves the agreed proposal.

**Exit** — Every scenario has an observable result. Resolve uncertainties affecting the contract or mark them as blockers.
