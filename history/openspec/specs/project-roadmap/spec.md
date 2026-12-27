# project-roadmap Specification

## Purpose

The roadmap helps agents and owners recover goals between sessions, choose available work, and record a verified outcome.

## Requirements

### Requirement: Roadmap in every project
The harness and all generated products SHALL include their own roadmap and local guidance by default.

#### Scenario: Default generation
- **WHEN** The user runs init or create
- **THEN** The product receives its own roadmap with a starter scenario, instructions, and checks. It omits harness history

#### Scenario: Recover context
- **WHEN** The agent starts a session without .work
- **THEN** ROADMAP.md shows current goals, order, dependencies, and history

### Requirement: Next goal selection
The tool SHALL suggest the first available goal in Next with all prerequisites met and preserve approved priorities.

#### Scenario: Unscheduled proposals
- **WHEN** Only Later, Ideas, or blocked goals are available
- **THEN** No next goal is selected and the file is unchanged

#### Scenario: Invalid data
- **WHEN** An ID is repeated, a prerequisite is missing, or dependencies form a cycle
- **THEN** Validation rejects the roadmap before writing

### Requirement: Verified completion
Agents SHALL link goals to workflows by ID. A linked goal requires successful verification and delivery of the candidate.

#### Scenario: Successful path
- **WHEN** A scheduled goal starts and passes verify and deliver
- **THEN** The goal moves through Now to Done with a verification marker. Local notes stay private

#### Scenario: Insufficient evidence
- **WHEN** CI fails, the candidate changes after verification, or only research finishes
- **THEN** The goal stays open

#### Scenario: Reopening a task
- **WHEN** The lead returns a delivered task for rework
- **THEN** The goal becomes active again. Dependent Next goals stay unavailable until it passes acceptance again

### Requirement: Local prerequisite availability
Before recommending or starting dependent work the harness SHALL check that locally managed prerequisites, including indirect ones, were accepted at a clean commit available in the starting history.

#### Scenario: Accepted work is still isolated
- **WHEN** an accepted managed prerequisite has an uncommitted candidate or a verified commit outside the selected history
- **THEN** the dependent goal stays unavailable without creating a checkpoint, moving its row or starting a writer

#### Scenario: Integrated work
- **WHEN** the verified revision becomes an ancestor of the starting commit and other requirements are met
- **THEN** the dependent task can start with the accepted changes in its history

#### Scenario: Portable backlog
- **WHEN** a completed row has no local managed checkpoint
- **THEN** ordinary roadmap ordering and dependency rules still apply
