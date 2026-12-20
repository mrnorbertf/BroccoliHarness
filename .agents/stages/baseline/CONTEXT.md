# Measure the baseline

[qa](../../../.codex/agents/qa.toml) owns `baseline`.

**Inputs** — Improvement criterion, environment, and synthetic workload.

Record command, version, input, and at least two measurements. For refactoring, use a cohesion metric with contract tests where appropriate.

**Exit** — Record an improvement threshold, regression limits, and enough details to reproduce.
