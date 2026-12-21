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

### Requirement: Share project specialist capacity

Active specialist assignments across workflows in a project SHALL share a single capacity limit. Eligible requests SHALL retain queue order across retries and resume as slots become available. Recovery SHALL prevent stale reservations and duplicate requests from occupying extra slots or starting extra assignments.

#### Scenario: Workflows share specialist slots and resume in queue order

- **WHEN** several workflows in one project request specialist assignments and exhaust the shared capacity
- **THEN** further requests queue, and each released slot goes to the oldest eligible request across those workflows without exceeding capacity

#### Scenario: Stale or duplicate reservations cannot consume specialist slots

- **WHEN** a reservation loses its valid assignment or a request is retried after losing its response
- **THEN** recovery frees the stale slot, a duplicate retains its original request identity and position or assignment, and neither can start an extra assignment

### Requirement: Promote confirmed project learning

Promotion SHALL require reviewed, sanitized wording and evidence confirming the lesson. It SHALL record the applicable scope and destination in the project's skills, guides, or references. Subsequent planning SHALL select promoted guidance only when its scope applies. Private journals SHALL remain private.

#### Scenario: Confirmed learning is promoted with evidence and retrieved in scope

- **WHEN** a lesson with confirming evidence and reviewed, sanitized wording is promoted to an applicable skill, guide, or reference
- **THEN** the promoted guidance records its scope and confirming evidence, and a subsequent plan for that scope discovers it

#### Scenario: Private or unconfirmed learning is excluded from promotion and retrieval

- **WHEN** promotion is attempted for private journal content or a lesson without confirmation, or a later plan falls outside promoted guidance's scope
- **THEN** private content stays in its journal, unconfirmed learning remains unpublished, and the planner does not retrieve private, unconfirmed, or out-of-scope content as applicable guidance

### Requirement: Evaluate actual workflow modes

Mode evaluations SHALL run comparable tasks end to end in Solo, Auto, and Team with equivalent starting inputs, prompts, and acceptance criteria. Reports SHALL record task and prompt identifiers, actual participant roles, acceptance evidence, elapsed time, and observed costs, marking unavailable measurements explicitly. Incomplete and failed trials SHALL remain visible and SHALL be excluded from accepted outcome and cost-per-accepted-result comparisons as accepted results.

#### Scenario: Completed mode runs record comparable prompts, roles, acceptance, and costs

- **WHEN** the same task completes in Solo, Auto, and Team from equivalent starting conditions
- **THEN** the report identifies the comparable inputs and prompts, records actual roles and acceptance evidence for each run, and reports elapsed time and available observed costs

#### Scenario: Incomplete or failed mode runs cannot count as accepted

- **WHEN** a mode run lacks required completion evidence or fails an acceptance gate
- **THEN** the report shows its status and reason and excludes it from accepted-result counts
