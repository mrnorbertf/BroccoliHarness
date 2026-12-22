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

### Requirement: Reuse scoped workflow context

The harness SHALL reuse stable context within a bounded task scope across real handoffs and mode evaluations. It SHALL refresh changed evidence and preserve independent acceptance of each run.

#### Scenario: Reuse bounded scoped context across handoffs and mode evaluations

- **WHEN** a real task hands off to another stage or an evaluation repeats the task with the same applicable inputs
- **THEN** the recipient can retrieve the stable context within the applicable scope and budget, and the run records whether that context was reused
- **AND** evaluation replays the same three historical tasks in Solo, Auto, and Team and records observed timing and token usage, the comparison controls, failures, and independent acceptance outcomes for all nine runs, with unavailable measurements identified

#### Scenario: Refresh changed evidence and preserve independent verdicts

- **WHEN** the task scope, reference inputs, or candidate evidence changes, or a previous run has an acceptance verdict
- **THEN** consumers resolve changed evidence against the current task and candidate, exclude out-of-scope context, and obtain a fresh independent verdict for the current run

### Requirement: Prioritize failed CI lanes on retry

A retry SHALL prioritize known failed CI lanes while preserving concurrency for expensive independent lanes. A final CI decision SHALL require every mandatory check on the final candidate.

#### Scenario: Prioritize failed CI lanes without serializing independent lanes

- **WHEN** a retry includes a previously failed lane and multiple expensive independent lanes
- **THEN** the failed lane receives scheduling priority and independent lanes can overlap where capacity permits

#### Scenario: Run every required final CI check

- **WHEN** fast or focused retry checks pass and final CI runs on the candidate
- **THEN** all required final checks run and final acceptance fails if any required check fails or has no successful result on that candidate

### Requirement: Reuse task-scoped Cargo artifacts safely

The harness SHALL make Cargo artifact reuse opt-in and task-scoped. Verification SHALL remain isolated and continue with a normal build when the reuse path cannot be used safely.

#### Scenario: Reuse opt-in task-scoped Cargo artifacts

- **WHEN** Cargo artifact reuse is enabled and a repeat run in the same task finds compatible artifacts
- **THEN** the run reuses those artifacts and reports reuse while producing results from the current candidate

#### Scenario: Isolate verification and fall back safely when Cargo reuse is unavailable

- **WHEN** reuse is disabled, artifacts belong to another task, or compatible artifacts cannot be read or reused safely
- **THEN** verification runs in isolation with a normal Cargo build, and acceptance depends on the current verification results

### Requirement: Cache immutable synthetic fixture inputs

The harness SHALL restrict fixture caching to immutable synthetic inputs and prepare an isolated writable copy for each run. It SHALL invalidate entries when source inputs change and rebuild invalid entries from the source.

#### Scenario: Reuse immutable synthetic fixture inputs through separate run copies

- **WHEN** two runs use the same synthetic fixture inputs and one run modifies its copy
- **THEN** both runs start from the same original inputs, and the modification affects only the run that made it

#### Scenario: Invalidate changed fixture inputs and recover from cache corruption

- **WHEN** fixture inputs change or an existing cache entry is missing files or corrupt
- **THEN** the next run rebuilds from the current source inputs and uses a new isolated copy without relying on the stale or corrupt entry

### Requirement: Diagnose and retry replay QA failures

The mode evaluator SHALL retain bounded, private diagnostics for explicit verification QA declines and SHALL accept a diagnostic as correction context only for a fresh, matching retry. Acceptance SHALL require fresh independent evidence on the retry candidate and all existing verification gates.

#### Scenario: Capture a private QA failure diagnostic

- **WHEN** verification QA explicitly declines a candidate and gives a safe failed check and cause
- **THEN** the local retry record contains bounded versions of the check and cause and identifies the originating failed attempt and its controls
- **AND** missing, unsafe, or unusable fields are represented as unavailable, with no inferred rationale
- **AND** the normal replay report keeps the failure classification and excludes diagnostic prose and raw QA output

#### Scenario: Retry the reported QA objection on a fresh candidate

- **WHEN** the coordinator explicitly retries a matching failed attempt with a usable failed check
- **THEN** the evaluator starts a fresh isolated run and supplies only the scoped correction to the implementer
- **AND** independent QA receives a neutral instruction to repeat the original check against the retry candidate, with the prior verdict and rationale excluded
- **AND** the retry remains failed unless fresh QA confirms the original check and the candidate meets every existing acceptance gate

#### Scenario: Reject stale retry controls and preserve existing replay reports

- **WHEN** a retry references an ineligible attempt or its task, mode, input, shared prompt, grader, model, or effort differs from the retry's current controls
- **THEN** the coordinator rejects the retry before using its diagnostic or launching agents
- **AND** reports still evaluate older rows without a diagnostic and the existing three cases across Solo, Auto, and Team under their original controls, while identifying assisted retries separately

### Requirement: Diagnose reviewer and contract gate declines

The mode evaluator SHALL retain bounded private diagnostics for explicit reviewer and contract declines. A usable diagnostic SHALL include an actionable allowlisted cause and check identifier and MAY include a valid index into the current acceptance criteria. The evaluator SHALL preserve existing report compatibility and SHALL keep private diagnostics and raw gate output out of public reports.

#### Scenario: Reviewer and contract declines retain bounded diagnostics

- **WHEN** a reviewer or contract gate explicitly declines with an allowlisted cause, a recognized failed check, and optionally a valid acceptance criterion index
- **THEN** the local record retains those bounded fields with the originating attempt and controls
- **AND** public reports preserve their failure classification and omit private diagnostics, free-form rationale, and raw gate output
- **AND** older records without diagnostic fields remain readable
- **AND** malformed or unavailable diagnostics leave the decline blocked and supply no recovery instructions

### Requirement: Recover missing gate evidence on the same revision

The mode evaluator SHALL allow at most one evidence recovery attempt for a decline solely due to missing evidence. The evaluator SHALL resolve that evidence through the existing trusted probe under the original controls and rerun the declining gate on the same candidate revision. A malformed, stale, failed, or unresolved recovery SHALL leave the gate blocked. All existing checks, role boundaries, independent review, and CI requirements SHALL remain in force.

#### Scenario: Evidence recovery repeats the declining gate on the same revision

- **WHEN** a reviewer or contract gate declines solely because a recognized check lacks evidence that the trusted probe can collect under the original controls
- **THEN** the evaluator makes at most one recovery attempt, retains the original decline, and uses valid evidence from the probe to repeat the declining gate on the same revision under the same controls
- **AND** the gate remains blocked if the evidence or diagnostic is unresolved or malformed, the revision or controls have changed, or the rerun fails to approve
- **AND** acceptance still requires every existing check and all required independent review and CI

### Requirement: Scoped planning model

Adaptive preview and start SHALL support the same explicit planning choice in the harness and generated projects and preserve existing defaults when omitted.

#### Scenario: Planning model affects only diagnosis and design

- **WHEN** an operator previews and starts an adaptive workflow with `--planning-model gpt-6.2-sol`
- **THEN** both plans select Sol only for selected `diagnose` and `design` stages
- **AND** routes, owners, permissions, checks and other model choices remain unchanged

### Requirement: Compact live planning handoff

The live evaluator SHALL preserve required stage ownership and evidence when reusing scoped context.

#### Scenario: Live planning reuses scoped evidence without skipping owners

- **WHEN** live evaluation uses the Sol planning policy
- **THEN** each selected diagnosis and design owner runs separately with read-only Sol at low effort and passes compact findings and evidence to subsequent owners
- **AND** owners reuse current scoped evidence and refresh missing or stale inputs without skipping required checks
- **AND** every other stage and the plain baseline use Astra at low effort
