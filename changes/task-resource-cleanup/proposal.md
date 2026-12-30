# task-resource-cleanup

## Goal

Retire merged task resources after local or external integration and show what was removed or retained.

## Why

Two isolated Git repositories retained both task branches after repeated cleanup. Users could not see disk usage reclaimed. A branch alone consumes little space. Build outputs inside the checkout can be large.

## Approach

Keep the existing evidence archive and ownership checks. Follow Orca’s separation of checkout removal from conditional local branch deletion. Preserve unknown branches and shared data.

## Scenarios

- Retire a clean merged task and report its size.
- Resume interrupted removal without deleting a moved or checked-out branch.
- Preserve local edits, private files, evidence and shared caches.
