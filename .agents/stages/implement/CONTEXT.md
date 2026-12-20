# Make the change

[implementer](../../../.codex/agents/implementer.toml) owns `implement`.

**Inputs** — Task, design, acceptance criteria, and write scope.

Start with a boundary test. Implement one complete path. Update affected contracts, consumers, and instructions.

Read applicable skills from `pnpm workflow status ID`. If scope is missing, use `pnpm workflow skills implement SCOPE` and [task scopes](../../CONTEXT.md#task-scopes).

Apply the [design decisions](../../CONTEXT.md#design-system) to every UI, including harness tools. Return to design if those choices change.

Report changed files, status, expected and actual focused checks, missing inputs, and contract versions for review.

**Exit** — Targeted tests pass, the diff stays within scope, and tasks.md is updated where present. If assumptions change, revisit design.
