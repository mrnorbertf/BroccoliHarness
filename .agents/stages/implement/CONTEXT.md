# Make the change

[implementer](../../../.codex/agents/implementer.toml) owns `implement`.

**Inputs** — Task, technical design, applicable UX decisions, acceptance criteria and write scope.

Review the planned checks, fixtures and expected evidence for the approved scenarios before writing code. The lead can read `verificationPlan` with `pnpm workflow status ID` in the initiating checkout.

Start with a boundary test. Implement one complete path. Update affected contracts, consumers, and instructions.

Use the skills printed on entry. Check status when resuming. If scope is missing, use `pnpm workflow skills implement SCOPE` and [task scopes](../../CONTEXT.md#task-scopes).

Apply the [design decisions](../../CONTEXT.md#design-system) to every UI, including harness tools. Return to design if those choices change.

For application work, prefix a normal test title with the task ID, for example `[add-task] Reject blank titles`. Match each proposal scenario title exactly after the prefix. See [scenario evidence](../../../docs/harness.md#scenario-evidence) for Rust and examples. Do this in the test itself without asking the owner to maintain another list.

Run affected tests only. For additional checks the lead can run `pnpm workflow quick ID` during iteration or `pnpm workflow focused ID` when a complete low-risk candidate is ready. Leave CI to the lead. Report changed files, status, expected and actual focused checks, missing inputs, and contract versions for review.

**Exit** — Targeted tests pass and the diff stays within scope. Report evidence for the accepted scenarios. If assumptions change, revisit design.
