## Goal

Retire completed task checkouts after integration while preserving evidence and useful work.

## Why

Generated Graphify output and local reports prevent cleanup even after a fast-forward. Historical review formats also prevent removal of integrated checkouts.

## Approach

Keep acceptance checks on merge. Archive ignored task reports on cleanup and retain private or dirty trees. Recover the Lingui guidance from the outstanding documentation branch.

### Scenario: Retire a merged task

Merge a completed branch, run cleanup twice and check that the branch and both evidence directories survive outside the retired checkout.
