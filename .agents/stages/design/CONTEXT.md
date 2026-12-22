# Design boundaries

[architect](../../../.codex/agents/architect.toml) owns `design`.

**Inputs** — Scenarios, catalog, baseline or reproduction, and architecture.

Reuse the diagnosis or baseline findings when their evidence still matches the current revision and scope. Follow the file and test references for gaps or changes. The design owner still checks constraints, dependencies, and risks and records the design decision.

Identify operation owner, consumers, dependencies, schema changes, and rollback. For UI address states and accessibility. For AI check budget and permissions.

Choose [scope guidance](../../CONTEXT.md#task-scopes). For API check types and errors. For UI use the [design system](../../CONTEXT.md#design-system), tokens, components, focus, and reduced motion. Record choices in `pass --ds`.

For public contracts record schema version, consumers, retries, and transition from the previous version. Give QA and contract testable examples.

**Exit** — Pass a minimal design, dependency-ordered tasks, the relevant evidence references, and a check per risk. Strictly validate a significant OpenSpec change. For local edits a short plan suffices.
