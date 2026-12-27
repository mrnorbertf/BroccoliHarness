# Acceptance on the integrated candidate

## Goal

Close each task only after a working user outcome on the version being delivered.

## Why

A shared green build can conceal a broken journey, an unavailable provider or failed recovery jobs. A manual roadmap edit must not erase a local verification failure.

## Approach

Use the workflow checkpoint to reconcile local status. Keep task observations distinct even when CI is shared. Review changed expectations after failures. Capture affected states in isolated browser contexts and inspect the resulting images and interactions. Require startup and recovery probes for runnable applications and distinguish real integrations from simulated results.

### Scenario: Separate acceptance on shared CI

A failing or missing task result blocks that task even when another task passes on the same candidate.

### Scenario: Preserve failed expectations

After a failed test a changed assertion needs a reason, independent review and a fresh run.
