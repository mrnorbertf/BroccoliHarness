---
name: broccoli-handoff
description: Resume a Broccoli task after a session change, blocker, or changed input. Prepare a handoff.
---

# Hand off a task

Check the [roadmap](../broccoli-roadmap/SKILL.md) and dependencies with `pnpm roadmap`.

Run `pnpm workflow status ID` per the [router](../../CONTEXT.md). Compare branch, SHA, diff, profile and linked artifacts. If inputs differ, mark dependent results stale and return with back. Resume a blocker with evidence it was resolved.

Record ID, stage, status, requirement paths, owner decisions, checks and results, limitations, and one next action. Use `pnpm artifacts graph ID` to review document links. For another machine, share an approved anonymized workflow report separately. Exclude tokens, dumps, and private documents.

Link the local [report](../../../docs/harness.md#workflow-reports) after delivery. Rebuild it with `pnpm workflow report ID` if needed. Verify image links and remove sensitive material before any approved sharing.

Include required roles from the checkpoint. After back or resume, repeat required assignments only. Check revisions before relying on reports.

Include the task branch and any pending merge. After an authorized external merge run `pnpm workflow cleanup ID`. Check the reported reason if cleanup retains the worktree. Keep local data safe. Record a useful [lesson](../../CONTEXT.md#workflow-feedback) once when appropriate.

On runners with the [client bridge](../../../docs/adaptive-runtime.md), read `pnpm workflow handoff ID` before reconnecting. Preserve event IDs across retries. After a block or changed revision, capture fresh evidence. Check the local writer PID and roadmap before recovering an interrupted write.
