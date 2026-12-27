---
name: broccoli-roadmap
description: Maintain ROADMAP.md when creating, planning, resuming, or handing off Broccoli work. Check dependencies and select the next goal.
---

# Roadmap

At session start the lead reads the [roadmap](../../../ROADMAP.md) and runs `pnpm roadmap`. Compare Now with Git, linked artifacts and the [router](../../CONTEXT.md). Run `pnpm workflow status ID` for an active task. If local history is missing, recover context from published artifacts and reverify. Subagents report proposals to the lead.

## Planning

- In a new product, replace the generic first scenario with a requested outcome. Name the user, action, and observable success condition. Include confirmed goals and account for planned modules.
- Match requests to existing goals. Use one row per verifiable result. Split larger goals into linked outcomes and share a slug across roadmap, workflow, and `changes/ID/` when present. Put implementation order in the technical design.
- Add significant work requested by the owner to Now. If already started, do this in discovery or diagnose before the first transition. Small edits can stay off the roadmap. Keep personal data, secrets, and raw notes out of Git.
- The owner sets Next order and moves goals among Next, Later, and Ideas. When asked what comes next, run `pnpm roadmap next`, explain prerequisites, and offer the result without starting it. Wait for dependent goals to pass acceptance.
- Update criteria when requirements change. For research, use a separate ID such as `research-import`. At findings, add only supported opportunities to Ideas with sources. Discuss strategy effects and get a decision. Close implementation goals after delivery.

## Acceptance

1. Link durable evidence before verify, if available. Run `pnpm roadmap check` and keep verified files stable through deliver.
2. At deliver compare criteria, evidence, and revision. Use back if they differ. The last successful pass moves the linked goal to Done. Task completion and release intent alone are insufficient.
3. After delivery or back, check the roadmap and `pnpm roadmap next`. Report open work and next action. If a write was interrupted, compare checkpoint and roadmap. When in doubt, return the goal to Now and verify again. Preserve concurrent edits.

See [format and commands](../../../docs/harness.md#roadmap).
