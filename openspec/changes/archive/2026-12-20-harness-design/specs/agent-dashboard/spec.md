## ADDED Requirements

### Requirement: Monitor readability
The monitor SHALL distinguish current work, completion and blockers with text and icons in dark and light themes and support keyboard theme selection.

#### Scenario: Inspect a task
- **WHEN** a user opens a short six-stage task with two one-line agent updates at 1280 × 800
- **THEN** the current stage, both agents and first short event fit without scrolling

#### Scenario: Storage unavailable
- **WHEN** the browser denies local storage and a user changes the theme
- **THEN** the selected task and controls remain usable in the chosen theme

#### Scenario: Narrow viewport
- **WHEN** a user selects a blocked task on a 320 px screen
- **THEN** the reason remains readable without horizontal scrolling
