# Check evidence before verification

## Goal

Developers should learn about missing task attribution and reporter wiring before installing dependencies or running CI.

## Why

A workspace can run Vitest without collecting titles. An audit can also run an unrelated green suite. Both waste a full verification attempt.

## Approach

Check statically discoverable titles and selected reporters in managed projects. Defer ambiguous runners to the existing acceptance gate.

### Scenario: Reject missing Vitest titles

- Fixture: A workspace test with a task title but no reporter on the selected workspace script.
- Evidence: Preflight identifies the missing reporter before install.

### Scenario: Reject an unlinked audit

- Fixture: A suite with literal titles attributed to another task.
- Evidence: Preflight identifies the missing task title before install.

### Scenario: Require passing results

- Fixture: A matching declaration with no passing result, then a passing run.
- Evidence: Discovery alone grants no acceptance. Only the passing result satisfies the scenario.
