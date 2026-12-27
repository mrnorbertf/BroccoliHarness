## ADDED Requirements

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
