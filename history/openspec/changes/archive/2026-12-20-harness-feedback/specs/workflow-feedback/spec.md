## ADDED Requirements

### Requirement: Local workflow evidence

The harness and new projects SHALL record selected committed workflow events locally without copying workflow notes, tool output or conversations.

#### Scenario: Retry after a failed check
- **WHEN** a verification fails, the task resumes and later completes
- **THEN** feedback includes separate failure, recovery and completion events with task, stage and harness version

#### Scenario: Changed candidate
- **WHEN** checks exit successfully but the candidate changes during verification
- **THEN** feedback distinguishes the changed candidate from a failed check

#### Scenario: Rejected transition or unavailable storage
- **WHEN** a transition is rejected before saving
- **THEN** it produces no feedback
- **WHEN** feedback storage fails after saving
- **THEN** the workflow retains its original result and reports the collection gap

### Requirement: Feedback inspection

Both environments SHALL support an explicit observation for a known task and read-only report and review commands.

#### Scenario: Shared pattern
- **WHEN** two tasks encounter the same pattern and one retries
- **THEN** report distinguishes occurrences from affected tasks and review prioritizes cross-task evidence with a proposed next check

#### Scenario: Invalid or missing data
- **WHEN** there is no log
- **THEN** both commands succeed with an empty result
- **WHEN** a log contains malformed records
- **THEN** both commands retain valid observations and warn without echoing invalid input
