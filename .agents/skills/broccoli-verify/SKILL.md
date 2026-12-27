---
name: broccoli-verify
description: Verify a Broccoli change before handoff with diff review, tests, boundaries, and reproducible evidence.
---

# Acceptance

Map each criterion to its command, observation, and gap. Include failure, retry, and affected consumers. Check the diff against scope and [operations](../../../docs/operations.md).

Select [task scope checks](../../CONTEXT.md#task-scopes). Use [Rust](../broccoli-rust-testing/SKILL.md) for API and [accessibility](../broccoli-better-accessibility/SKILL.md) and [Playwright](../broccoli-playwright-expert/SKILL.md) for UI.

Inspect [verification levels](../../../docs/harness.md#verification-levels). Use existing focused results and test gaps. Avoid repeating the full suite. For delegated QA, the lead confirms and closes the assignment. In Solo, verify directly. At verify the lead runs `pnpm workflow verify ID "Environment and evidence"`. Append `--full` after all flags for release or risks beyond the file policy. For any UI, include [design system](../../CONTEXT.md#design-system), screen widths, keyboard, network failure, and reduced motion results via `--ds`. For data, check isolation and migration. For AI, verify quality, spend, and authorized transfers. For improvements, repeat the baseline. Read all routed UI skills in full. Follow the design system JSON contract for `--ds`. Inspect the current narrow and wide screenshots and exercise the changed flow through its actual outcome and recovery. Block on defects or missing evidence.

Record SHA, dirty state, commands, and specific failures. Verify VPS load, restore, and release readiness separately. Rerun checks when the candidate changes.

Use `pnpm workflow status ID` if the stage or assignment state is unclear. Obtain required contract and reviewer reports. Distinguish incompatible versions, defects, and missing evidence. For writes, verify retry after a committed write and read the service state to count objects.

Check the task directory printed by status. Run `pnpm preflight` there to diagnose prerequisites. Start workflow verification from the initiating checkout. Resolve isolation failures before retrying. Record a [reusable lesson](../../CONTEXT.md#workflow-feedback) when a failure reveals a preventable issue.

For [adaptive review](../../../docs/adaptive-runtime.md), check independent reviewer identity, launch and outcome on this attempt and revision. Report manual attestations as such. A stopped agent supplies no approval. Run the ordinary verification command even when the client streams other stage results.

- Reviewed lesson · e2e · Keep failed browser checks in the results and report follow-up probes separately. · docs/adaptive-runtime.md#L112 · a4db03b37d9fc5c5
