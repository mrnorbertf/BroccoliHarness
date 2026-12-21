## ADDED Requirements

### Requirement: Reuse scoped workflow context

The harness SHALL reuse stable context within a bounded task scope across real handoffs and mode evaluations. It SHALL refresh changed evidence and preserve independent acceptance of each run.

#### Scenario: Reuse bounded scoped context across handoffs and mode evaluations

- **WHEN** a real task hands off to another stage or an evaluation repeats the task with the same applicable inputs
- **THEN** the recipient can retrieve the stable context within the applicable scope and budget, and the run records whether that context was reused
- **AND** evaluation replays the same three historical tasks in Solo, Auto, and Team and records observed timing and token usage, the comparison controls, failures, and independent acceptance outcomes for all nine runs, with unavailable measurements identified

#### Scenario: Refresh changed evidence and preserve independent verdicts

- **WHEN** the task scope, reference inputs, or candidate evidence changes, or a previous run has an acceptance verdict
- **THEN** consumers resolve changed evidence against the current task and candidate, exclude out-of-scope context, and obtain a fresh independent verdict for the current run

### Requirement: Prioritize failed CI lanes on retry

A retry SHALL prioritize known failed CI lanes while preserving concurrency for expensive independent lanes. A final CI decision SHALL require every mandatory check on the final candidate.

#### Scenario: Prioritize failed CI lanes without serializing independent lanes

- **WHEN** a retry includes a previously failed lane and multiple expensive independent lanes
- **THEN** the failed lane receives scheduling priority and independent lanes can overlap where capacity permits

#### Scenario: Run every required final CI check

- **WHEN** fast or focused retry checks pass and final CI runs on the candidate
- **THEN** all required final checks run and final acceptance fails if any required check fails or has no successful result on that candidate

### Requirement: Reuse task-scoped Cargo artifacts safely

The harness SHALL make Cargo artifact reuse opt-in and task-scoped. Verification SHALL remain isolated and continue with a normal build when the reuse path cannot be used safely.

#### Scenario: Reuse opt-in task-scoped Cargo artifacts

- **WHEN** Cargo artifact reuse is enabled and a repeat run in the same task finds compatible artifacts
- **THEN** the run reuses those artifacts and reports reuse while producing results from the current candidate

#### Scenario: Isolate verification and fall back safely when Cargo reuse is unavailable

- **WHEN** reuse is disabled, artifacts belong to another task, or compatible artifacts cannot be read or reused safely
- **THEN** verification runs in isolation with a normal Cargo build, and acceptance depends on the current verification results

### Requirement: Cache immutable synthetic fixture inputs

The harness SHALL restrict fixture caching to immutable synthetic inputs and prepare an isolated writable copy for each run. It SHALL invalidate entries when source inputs change and rebuild invalid entries from the source.

#### Scenario: Reuse immutable synthetic fixture inputs through separate run copies

- **WHEN** two runs use the same synthetic fixture inputs and one run modifies its copy
- **THEN** both runs start from the same original inputs, and the modification affects only the run that made it

#### Scenario: Invalidate changed fixture inputs and recover from cache corruption

- **WHEN** fixture inputs change or an existing cache entry is missing files or corrupt
- **THEN** the next run rebuilds from the current source inputs and uses a new isolated copy without relying on the stale or corrupt entry
