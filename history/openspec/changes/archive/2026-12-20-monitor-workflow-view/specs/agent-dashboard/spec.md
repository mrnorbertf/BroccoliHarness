## MODIFIED Requirements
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
