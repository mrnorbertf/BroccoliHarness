## ADDED Requirements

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
