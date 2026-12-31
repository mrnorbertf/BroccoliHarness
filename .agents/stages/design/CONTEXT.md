# Design boundaries

[architect](../../../.codex/agents/architect.toml) owns `design`.

**Inputs** — Proposal when present, scenarios, catalog, baseline or reproduction, and architecture.

Reuse the diagnosis or baseline findings when their evidence still matches the current revision and scope. Follow the file and test references for gaps or changes. The design owner still checks constraints, dependencies, and risks and records the design decision.

Identify operation owner, consumers, dependencies, schema changes, and rollback. For UI address states and accessibility. For AI check budget and permissions.

Choose [scope guidance](../../CONTEXT.md#task-scopes). For API check types and errors. For UI use the [design system](../../CONTEXT.md#design-system), tokens, components, focus, and reduced motion. Record choices in `pass --ds`.

For public contracts record schema version, consumers, retries, and transition from the previous version. Give QA and contract testable examples.

For a material change, draft `changes/ID/design.md` with a `[Proposal](proposal.md)` link. Explain the planned technical solution, dependencies, order of work and how to verify each risk. For interfaces, draft `ux.md` with `[Proposal](proposal.md)` and `[Design](design.md)` links. Specify layout, visual hierarchy, tokens, responsive behavior, interaction states and accessibility. Refer to approved design sources.

**Exit** — The lead saves approved drafts and runs `pnpm artifacts:validate` in the task tree. Check the Graphify links with `pnpm artifacts graph ID`. A short plan suffices for a small local edit without documents.

For a structural UI change, follow [design delivery](../../../docs/design-delivery.md). Inspect the old screen and compare two layouts. Record a composition plan with one owner per fact and a primary action per journey. Validate it with the composition command before implementation. Use the project module and explain each exception. Record motion triggers, interruption and the reduced-motion frame.
