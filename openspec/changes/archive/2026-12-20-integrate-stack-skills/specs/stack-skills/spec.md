## ADDED Requirements

### Requirement: Traceable provenance
The harness SHALL validate each adaptation against its pinned source and preserve provenance in generated products.

#### Scenario: Snapshot corruption
- **WHEN** The original bytes change while the digest stays the same
- **THEN** The BroccoliHarness check fails

#### Scenario: Product generation
- **WHEN** The user creates a new product
- **THEN** The product includes adapted instructions, licenses, and the registry without activating source snapshots

### Requirement: Contextual selection
The workflow SHALL recommend skills by stage and explicit task scope.

#### Scenario: API verification
- **WHEN** A task scoped to api enters verify
- **THEN** The Rust testing skill appears without UI recommendations

#### Scenario: Legacy checkpoint
- **WHEN** A task was created without scopes
- **THEN** Its original transitions and status are preserved

### Requirement: Version monitoring
The update check SHALL distinguish changes inside a skill directory from unrelated repository changes without editing local instructions.

#### Scenario: Skill documentation changes
- **WHEN** A link or example changes in a subdirectory of the upstream skill
- **THEN** The check flags that skill for review

#### Scenario: GitHub unavailable
- **WHEN** The API does not respond
- **THEN** The command reports an incomplete check and exits nonzero
