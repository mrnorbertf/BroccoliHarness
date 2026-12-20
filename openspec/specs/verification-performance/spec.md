# verification-performance Specification

## Purpose

Reduce repeated local work for agents while retaining full integration checks and visible evidence.

## Requirements

### Requirement: Proportionate verification
The harness and generated projects SHALL select checks from changes since the task started, including local files, and require complete CI for integration.

#### Scenario: Narrow change
- **WHEN** a managed task edits ordinary documentation only
- **THEN** verification validates documentation without running a product build and labels the result as focused

#### Scenario: Uncertain or sensitive changes
- **WHEN** the comparison is unavailable, a dependency or public contract changes, or scope is unknown
- **THEN** verification runs full CI and fails delivery on error

### Requirement: Accountable reuse
The workflow SHALL record elapsed time and steps, and reuse only successful focused checks for identical inputs.

#### Scenario: Unchanged candidate
- **WHEN** the lead verifies the same isolated focused candidate and environment
- **THEN** the report identifies reused steps and the monitor exposes the breakdown by keyboard

#### Scenario: Changed candidate
- **WHEN** files or verification inputs change after focused checks
- **THEN** previous results cannot satisfy verification

### Requirement: Application scope matches the candidate
A declared application task with a reliable Git comparison SHALL NOT satisfy verification with only documentation, planning artifacts or an empty change, even when full CI is requested.

#### Scenario: Missing implementation
- **WHEN** a web feature changes only README and submits nonempty design and verification notes
- **THEN** verification identifies the missing implementation and delivery remains unavailable

#### Scenario: Documentation work
- **WHEN** a documentation task without application scope changes only Markdown
- **THEN** the existing documentation checks can satisfy verification

#### Scenario: Recovery
- **WHEN** the candidate gains implementation changes and verification is retried
- **THEN** the selected checks run against the revised candidate

### Requirement: Evidence for requested behavior
The workflow SHALL connect each required scenario of a new behavior change to a passing test from the verified candidate or an explicitly recorded manual exception. A small change without a delta SHALL use the task as its single criterion.

#### Scenario: Named tests cover the change
- **WHEN** each required behavior has a matching passing test in the selected suites
- **THEN** ordinary verification records the test name, suite and result alongside the revision without a separate evidence command

#### Scenario: Unrelated results stay blocked
- **WHEN** evidence is missing, skipped, unrelated or stale
- **THEN** a successful suite exit or a free-form verification note alone cannot approve the change

#### Scenario: Manual observation is visible
- **WHEN** a named criterion has an explicit manual exception with an observation
- **THEN** the report distinguishes it from automated proof and every other criterion and ordinary check still applies

#### Scenario: Lightweight planning
- **WHEN** a solo developer maintains notes, a documentation task or a legacy checkpoint
- **THEN** no scenario form, extra service or new test command is required
