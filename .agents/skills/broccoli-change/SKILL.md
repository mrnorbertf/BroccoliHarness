---
name: broccoli-change
description: Run a feature, bugfix, improvement, or research task with ICM and linked artifacts.
---

# Change a project

Use [broccoli-roadmap](../broccoli-roadmap/SKILL.md) and confirm the goal ID.

Read the [router](../../CONTEXT.md), Git status, and active changes. Look for an existing task. Move research to feature only when implementation is requested.

For changes to contracts, data, access or multiple components, the lead runs `pnpm artifacts init ID` in the task tree. Add `--ui` for interfaces. Follow the [artifact guide](../../../docs/artifacts.md). Put goals, rationale, approach and positive and negative scenarios in the proposal. Link the technical design to the proposal and the visual plan to both. Validate with `pnpm artifacts:validate` and check the links with `pnpm artifacts graph ID`. For a focused defect, reproduce before fixing. For an improvement, capture a baseline.

The lead sets [scopes](../../CONTEXT.md#task-scopes) with `--scope` and passes relevant skills from `pnpm workflow status ID`. All UI work requires `ui` and a [design system check](../../CONTEXT.md#design-system). For old tasks, use `pnpm workflow skills STAGE SCOPE`.

Choose the mode after inspection, preserve requested modes and skip routine Solo self-assignments. Record delegated and explicitly required assignments per AGENTS.md and the router. Subagents report to the lead, who updates the checkpoint. Load the role and inputs for the current stage. Return to the first affected stage when assumptions change. Run [verification](../broccoli-verify/SKILL.md) before deliver. Keep accepted paths stable after delivery.

Choose [additional roles](../../../docs/harness.md#role-assignments) by risk. Use explorer to locate unknown owners and contract for API or MCP changes. Declare required results in `--roles` at start and check the current finish before moving on.

Run workflow commands from the initiating checkout. Share the [task worktree](../../../docs/harness.md#task-worktrees) path with all specialists and keep edits, specs and focused checks there.

For an approved [adaptive start](../../../docs/adaptive-runtime.md), inspect the plan first and keep explicit route, mode and scope choices. Use `pnpm workflow replan ID "Reason"` when the diff introduces risk. Only the lead connects a trusted event stream. Record actual outcomes and keep manual commands available.
