# agent-dashboard Specification

## Purpose
Show local task progress and agent activity without publishing session contents.

## Requirements

### Requirement: Execution mode
The lead SHALL follow the task mode at every stage and remain solely responsible for the checkpoint.

#### Scenario: Default mode
- **WHEN** A task starts without a mode or an old checkpoint opens
- **THEN** The lead uses Auto and delegates independent work at their discretion

#### Scenario: One agent
- **WHEN** Someone tries to record a subagent assignment in Solo
- **THEN** The CLI rejects the change

#### Scenario: Team
- **WHEN** A Team stage assigned to a specialist lacks a completed assignment for that stage
- **THEN** The workflow stays at that stage even if a previous attempt has a result

### Requirement: Local monitoring
The dashboard SHALL display the current route, activity, and status from local events.

#### Scenario: Parallel work
- **WHEN** The lead assigns two agents and marks one finished
- **THEN** Both agents appear with their own activity and status without a page reload

#### Scenario: Connection lost
- **WHEN** The server becomes unavailable
- **THEN** The dashboard displays the connection loss and last known data, then resumes updates when the server returns

#### Scenario: Privacy
- **WHEN** Codex sends an event with tool arguments and a response
- **THEN** The log and HTTP response omit their contents
