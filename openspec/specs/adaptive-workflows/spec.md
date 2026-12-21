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

### Requirement: Record independent planner recommendations

Adaptive starts SHALL compute and record the planner's recommendation and its rationale before applying explicit overrides. The workflow SHALL distinguish the recommendation from the effective plan and continue to load existing checkpoints.

#### Scenario: Adaptive start records the planner recommendation before applying overrides

- **WHEN** an adaptive workflow starts with an explicit choice that differs from the planner's recommendation
- **THEN** its record shows the independent recommendation and its reasons, and the effective plan honors the choice while preserving mandatory gates

#### Scenario: Legacy workflow records load without a planner recommendation

- **WHEN** a checkpoint created before recommendation recording is read or resumed
- **THEN** it retains its effective plan and the missing recommendation remains distinguishable from an observed recommendation

### Requirement: Preserve task-owned scope across rebases

After a task rebase, the harness SHALL evaluate the task's scope and risk using its owned changes and SHALL verify the composed candidate before integration.

#### Scenario: Rebase preserves owned scope and verifies the composed change

- **WHEN** a workflow with task-owned changes is rebased onto an upstream workflow and subsequently verified for integration
- **THEN** its owned changes still determine task scope and risk, and full CI covers the candidate containing both upstream and task-owned changes

#### Scenario: Rebase excludes changes inherited from the upstream workflow

- **WHEN** a rebase introduces higher-risk files that are owned entirely by the upstream workflow
- **THEN** those inherited files do not increase the current workflow's task-owned scope or risk

### Requirement: Report observed execution metrics

The harness SHALL record observed model identifiers, token use including cached tokens, wait and execution duration, and cost when provided. It SHALL represent unavailable values distinctly from observed zeroes and SHALL exclude raw transcripts from recorded workflow evidence.

#### Scenario: Execution records observed usage and timing

- **WHEN** execution provides model, usage, timing and cost observations
- **THEN** workflow evidence reports the supplied model and measurements, including cached tokens, waiting and execution duration

#### Scenario: Unavailable usage and timing remain explicit without retaining transcripts

- **WHEN** execution supplies only partial metrics or includes raw transcript text in its source
- **THEN** workflow evidence identifies missing metrics, preserves supplied values including zeroes, and excludes transcript text

### Requirement: Safely reuse focused checks on verification retries

Verification retries SHALL reuse eligible successful focused checks only for matching check inputs in the same trusted execution environment. Integration SHALL require full CI on the composed candidate.

#### Scenario: Verification retry reuses eligible successful checks

- **WHEN** verification is retried with a successful focused check whose inputs and trusted execution environment are unchanged
- **THEN** the retry reuses its result and runs the remaining required checks

#### Scenario: Failed or stale checks cannot satisfy the integration gate

- **WHEN** a previous check failed, its inputs or environment changed, or only focused results are available before integration
- **THEN** failed and stale results do not count as successful evidence, and integration requires a successful full CI run on the composed candidate
