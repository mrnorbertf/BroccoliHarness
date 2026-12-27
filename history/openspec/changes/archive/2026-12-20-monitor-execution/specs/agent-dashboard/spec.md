## MODIFIED Requirements

### Requirement: Execution mode
The lead SHALL follow the task mode at every stage and remain solely responsible for the checkpoint.

#### Scenario: Default mode
- **WHEN** a task starts without a mode or an old checkpoint opens
- **THEN** Auto delegates a substantive assignment for medium work and splits large work with independent verification, recording limitations when delegation is unavailable

#### Scenario: One agent
- **WHEN** Someone tries to record a subagent assignment in Solo
- **THEN** The CLI rejects the change

#### Scenario: Team
- **WHEN** A Team stage assigned to a specialist lacks a completed assignment for that stage
- **THEN** The workflow stays at that stage even if a previous attempt has a result

## ADDED Requirements

### Requirement: Stage execution evidence
The monitor SHALL separate planned roles from actual assignments and Codex observations for current and past attempts.

#### Scenario: Observed launch
- **WHEN** a matching subagent start and a model are observed
- **THEN** the participant shows confirmed launch, a task-local context and the observed model even after the stage ends

#### Scenario: Missing or stale telemetry
- **WHEN** only a workflow assignment exists or the start belongs to a previous attempt
- **THEN** the monitor shows unconfirmed launch and unknown model for the assignment without borrowing previous evidence or profile defaults

#### Scenario: Lead covers several roles
- **WHEN** the same main session works under different roles
- **THEN** the same main chat label appears across those stages without exposing the raw session identifier
