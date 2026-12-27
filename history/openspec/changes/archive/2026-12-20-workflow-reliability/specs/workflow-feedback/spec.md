## ADDED Requirements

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
