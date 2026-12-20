# adaptive-workflows Specification

## Purpose

Select workflow stages and guidance from the task and the project's constraints. Preserve required acceptance evidence when execution moves between chat and Workspace or when the plan changes.

## Requirements

### Requirement: Shared workflow planning

The harness SHALL select a plan from task constraints and local project evidence and preserve required acceptance gates during execution.

#### Scenario: Select relevant project knowledge

- **WHEN** planning against a project with scoped guidance
- **THEN** the plan identifies applicable guidance and skills

#### Scenario: Respect explicit choices and project routes

- **WHEN** the request specifies a route or mode supported by the project
- **THEN** plan selection honors that choice and uses the project's route definition

#### Scenario: Replan without weakening gates

- **WHEN** a workflow changes risks or scope mid-task
- **THEN** replanning retains required gates and invalidates affected evidence

#### Scenario: Replay client events safely

- **WHEN** workflow client events are replayed
- **THEN** duplicates or stale events produce no extra progress

#### Scenario: Separate inherited changes from task risk

- **WHEN** a task starts with existing workspace changes
- **THEN** planning distinguishes those changes from the task's own risk

#### Scenario: Plan Workspace execution without widening access

- **WHEN** Workspace starts a task using the shared plan
- **THEN** Workspace keeps its sandbox and approval boundary and limits delegation to client capabilities
