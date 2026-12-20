# workflow-feedback Specification

## Purpose

Help maintainers identify recurring workflow problems across tasks while keeping feedback local to each checkout.

## Requirements

### Requirement: Local workflow evidence

The harness and new projects SHALL record selected committed workflow events locally without copying workflow notes, tool output or conversations.

#### Scenario: Retry after a failed check
- **WHEN** a verification fails, the task resumes and later completes
- **THEN** feedback includes separate failure, recovery and completion events with task, stage and harness version

#### Scenario: Changed candidate
- **WHEN** checks exit successfully but the candidate changes during verification
- **THEN** feedback distinguishes the changed candidate from a failed check

#### Scenario: Rejected transition or unavailable storage
- **WHEN** a transition is rejected before saving
- **THEN** it produces no feedback
- **WHEN** feedback storage fails after saving
- **THEN** the workflow retains its original result and reports the collection gap

### Requirement: Feedback inspection

Both environments SHALL support an explicit observation for a known task and read-only report and review commands.

#### Scenario: Shared pattern
- **WHEN** two tasks encounter the same pattern and one retries
- **THEN** report distinguishes occurrences from affected tasks and review prioritizes cross-task evidence with a proposed next check

#### Scenario: Invalid or missing data
- **WHEN** there is no log
- **THEN** both commands succeed with an empty result
- **WHEN** a log contains malformed records
- **THEN** both commands retain valid observations and warn without echoing invalid input

### Requirement: Anonymous snapshot export

The shared CLI SHALL export only aggregate counts grouped by fixed workflow signals and standard stages or by explicit observation category. No source or task identifiers, user-defined strings, timestamps or text may be exported.

#### Scenario: Export private observations
- **WHEN** a generated project exports a mix of workflow events, custom stages, explicit notes and synthetic examples
- **THEN** the file contains only the schema version, allowed group labels and counts of events and distinct tasks, with custom stages grouped as other and synthetic examples excluded

#### Scenario: Local scope
- **WHEN** a checkout exports after importing another snapshot
- **THEN** the exported counts still reflect only its local log

### Requirement: Offline feedback import

The receiver SHALL validate each snapshot before replacing the selected local slot and show imported evidence separately from local observations.

#### Scenario: Repeated and updated import
- **WHEN** a snapshot is replayed and later refreshed in the same slot
- **THEN** only the latest imported snapshot contributes to totals and the local event log stays unchanged

#### Scenario: Independent sources
- **WHEN** the same signal occurs in two different slots
- **THEN** report and review show the cross-slot recurrence without inventing task IDs

#### Scenario: Invalid data
- **WHEN** a snapshot includes unrecognized fields, labels, unsupported versions, duplicated groups or inconsistent counts
- **THEN** import fails without retaining the rejected payload, printing private values or changing accepted data

### Requirement: Connected project collection

The harness SHALL remember explicitly connected local checkouts in private ignored storage and refresh their anonymous snapshots with one command. It SHALL neither modify a source nor run its scripts.

#### Scenario: Repeated collection
- **WHEN** two projects are connected, one is connected again by an equivalent path and collection runs twice
- **THEN** each project contributes once in a stable slot, existing manual slots are reserved and report and review use the refreshed totals

#### Scenario: Privacy and scope
- **WHEN** a connected source has private notes and a nested import
- **THEN** only the local journal contributes allowed version 1 aggregates and neither collection output nor snapshots contain project paths, task names or note text

#### Scenario: Partial failure
- **WHEN** one project becomes unavailable or has a damaged journal
- **THEN** its last valid snapshot remains intact, the remaining connections refresh and the command identifies the failed slot with a nonzero exit

#### Scenario: Disconnect
- **WHEN** a connection is removed
- **THEN** its managed snapshot stops contributing and subsequent collection skips that project without affecting other slots

### Requirement: Isolated workflow verification

Both environments SHALL automatically run workflow verification in a disposable Git worktree when a committed project root is available and keep evidence in the initiating checkout.

#### Scenario: Verify a working candidate
- **WHEN** a task verifies staged, unstaged, deleted and untracked inputs
- **THEN** CI sees the candidate without private ignored files, preserves the original index and files, and removes its temporary worktree on success or failure

#### Scenario: Parallel changes
- **WHEN** the initiating checkout changes during isolated checks
- **THEN** the verified revision remains identifiable and a different revision cannot be delivered against its evidence

#### Scenario: First checkout
- **WHEN** there is no Git repository or no first commit
- **THEN** verification runs in place and checks for changed inputs as before

### Requirement: Toolchain preflight

Both environments SHALL check the Node, pnpm, Rust and Cargo prerequisites before costly verification.

#### Scenario: Missing prerequisite
- **WHEN** a required tool is unavailable or incompatible
- **THEN** verification stops early with a recovery hint, records a distinct environment failure and permits retry after repair

### Requirement: Actionable feedback

The shared CLI SHALL support structured agent observations and prompt the lead at relevant workflow transitions without copying raw workflow text.

#### Scenario: Capture a lesson
- **WHEN** an agent records an observation, cause and proposed improvement
- **THEN** local review shows the explanation and proposal while export and collection include only the existing anonymous counts

#### Scenario: Existing journal
- **WHEN** old observations lack the extra fields
- **THEN** local review and anonymous aggregation still work

### Requirement: Managed task worktrees

Implementation tasks on a committed local branch SHALL use a separate worktree by default in both environments.

#### Scenario: Confirmed integration
- **WHEN** a task is complete, clean and its tip is integrated into its base
- **THEN** the workflow removes the managed worktree by default and preserves its branch and evidence

#### Scenario: Pending work
- **WHEN** a task is unfinished, unmerged, dirty or contains private ignored files
- **THEN** cleanup preserves the task checkout

#### Scenario: Existing changes
- **WHEN** the owner opts out at start
- **THEN** the workflow works in the initiating checkout
