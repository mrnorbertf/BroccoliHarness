# Acceptance and local history

The workflow checkpoint is the local source of truth. The roadmap and report describe its outcome. A green build for another task, a manual checklist, or a previous attempt cannot close this task.

## Checking a decision

Use `pnpm roadmap check` and `pnpm workflow report ID` from the initiating checkout. Inspect the latest attempt, its revision, each named scenario, application results and the reviewed UI images. The report retains previous failures, retry history, check reuse, shared CI provenance, expectation changes and independent review. An absent application observation cannot establish real provider behavior.

When local history exists, a delivered row requires an active verification on the delivered revision, passing or eligible reused checks, evidence for every named scenario and a delivery event. Blocked integration invalidates the outcome. The CLI also compares the published row to the accepted wording for newly delivered tasks. A conflicting Done row appears in Now with a diagnostic and cannot satisfy prerequisites. Both roadmap check and workflow check fail until the discrepancy is corrected.

When a local checkpoint is unavailable, historical Markdown remains readable. Recover the checkpoint, inspect the published evidence or repeat acceptance before relying on imported history. These checks assume trusted local files and reporters. They cannot authenticate a deliberately rewritten checkpoint.

## Recovery

1. Preserve the checkpoint, original failure, report and task worktree. Restore missing roadmap rows from the accepted version. Use `pnpm workflow back ID verify "Explain the missing evidence"` to reopen an invalid delivery. Revisit implementation for a confirmed defect.
2. Repeat affected journeys, visual review and application probes on the corrected candidate. A failed integration returns to verification. Resolve the cause, resume and run full verification again before delivery.
3. Refresh the report and compare the final revision. Confirm archived images in `.work/reports/ID/` before moving any private captures out of the managed worktree. Preserve capture manifests, difference images and original failure evidence needed for investigation. The cleanup command intentionally retains ignored private files.
4. Integration still requires authorization. The managed merge checks the current task tip and accepted checkpoint and runs full CI when the original checks were focused.
