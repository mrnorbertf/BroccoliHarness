# Design boundaries

[architect](../../../.codex/agents/architect.toml) owns `design`.

**Inputs** — Scenarios, catalog, baseline or reproduction, and architecture.

Identify operation owner, consumers, dependencies, schema changes, and rollback. For UI address states and accessibility. For AI check budget and permissions.

Choose [scope guidance](../../CONTEXT.md#task-scopes). For API check types and errors. For UI use the [design system](../../CONTEXT.md#design-system), tokens, components, focus, and reduced motion. Record choices in `pass --ds`.

For public contracts record schema version, consumers, retries, and transition from the previous version. Give QA and contract testable examples.

**Exit** — Record a minimal design, dependency-ordered tasks, and a check per risk. Strictly validate a significant OpenSpec change. For local edits a short plan suffices.
