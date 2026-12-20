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

### Requirement: Monitor readability
The monitor SHALL distinguish current work, completion and blockers with text and icons in dark and light themes and support keyboard theme selection.

#### Scenario: Inspect a task
- **WHEN** a user opens a short six-stage task with two one-line agent updates at 1280 × 800
- **THEN** the current stage and both agents fit without scrolling and each assignment appears once in Workflow

#### Scenario: Storage unavailable
- **WHEN** the browser denies local storage and a user changes the theme
- **THEN** the selected task and controls remain usable in the chosen theme

#### Scenario: Narrow viewport
- **WHEN** a user selects a blocked task on a 320 px screen
- **THEN** the reason remains readable without horizontal scrolling

#### Scenario: Review history
- **WHEN** the user selects Activity
- **THEN** the selected task stays open and its events can be filtered by source

#### Scenario: Empty search on a phone
- **WHEN** a search has no matches and the user resets the filters
- **THEN** the task links return and keyboard focus goes to search
