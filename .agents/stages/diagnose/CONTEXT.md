# Reproduce the defect

[implementer](../../../.codex/agents/implementer.toml) owns `diagnose`.

**Inputs** — Discrepancy, expected outcome, version, and safe fixture.

Reduce the failure to a failing test. For flakes, preserve anonymized observations and compare possible causes.

For a complex path, ask [explorer](../../../.codex/agents/explorer.toml) for a map from entry to failure and tests. The implementer owns reproduction.

**Exit** — Pass expected and actual behavior, the smallest safe reproduction, the relevant file or test locator, and the result of a check that detects the original failure. Include constraints and any missing evidence. If the contract must change, finish assignments and run `pnpm workflow reclassify ID "Contract change"`. Continue in feature discovery and requirements under the same ID.
