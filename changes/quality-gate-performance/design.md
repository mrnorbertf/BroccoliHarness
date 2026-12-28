# Harness check timing and regression signals

[Proposal](proposal.md)

## Boundaries

The native runner waits on each subprocess by PID on macOS and Linux and reads the kernel's user and system time for that wait. This avoids racing snapshots of all children across concurrent lanes. Keep the standard wait elsewhere and leave CPU absent for in-process checks, unsupported platforms and failed launches. Detached work and descendants whose usage was not collected by their parent are outside this measure.

Preserve parallel dispatch, output readers, exit status, gate order, test names and retry semantics. Compare a concurrent test batch with Harness tests separated from its other lanes in ABBA order. Use the same checkout, warmed build and tests. Keep full CI repeats isolated and sequential. Record measurements outside the candidate.

## Implementation and compatibility

1. Exercise concurrent commands, failures, budget boundaries and old rows in Rust tests.
2. Add optional integer cpuMs to fresh JSONL rows. Keep budget values with Harness rows so old checks retain the limits used at execution. Print non-blocking warnings for exceeded elapsed or CPU limits even without a timing file. Calibrate initial thresholds conservatively and document their machine dependence.
3. Preserve validated optional fields in verification, report and dashboard data. Skip comparisons on reused rows. Historical rows without metrics remain readable. Keep generated and adopted project checks free of Harness budgets.
4. Run focused tests and repeated full checks. Compare wall time, CPU and coverage. Revert runner, adapters and guidance together to roll back. Earlier readers ignore optional fields.
