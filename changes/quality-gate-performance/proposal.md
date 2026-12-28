# Measure Harness quality gates

## Goal

Give maintainers CPU and elapsed time budgets for expensive Harness checks. Identify regressions without removing tests or weakening evidence.

## Why

Two full local checks of identical source took 251 and 382 seconds. The existing timer reports elapsed time for overlapping checks. It cannot tell maintainers how much CPU each command used.

## Approach

Measure fresh commands in the Rust runner, carry optional CPU measurements through verification and report budget overruns by gate. Compare concurrent execution with a split schedule on the same inputs. Keep the current schedule unless measurements justify a change. Repeat full isolated CI on one candidate.

### Scenario: Attribute parallel gate costs

Two overlapping commands keep independent elapsed and CPU measurements. Child status and captured output remain intact. Unsupported measurements stay unknown.

### Scenario: Detect gate budget overruns

A gate at its limits stays within budget. Exceeding either limit identifies the gate, metric, observed value and limit. The check still records real test failures and passing evidence.

### Scenario: Preserve historical verification evidence

Fresh measurements survive verification and reporting. Older rows without CPU data remain valid. Reused measurements are excluded from new cost comparisons and malformed data cannot appear as valid CPU time.
