# stack-skills Specification

## Purpose
Provide agents with verified local instructions for the current stage and technical scope.

## Requirements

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

### Requirement: Creative work and explanations
The workflow SHALL select local adaptations for explicitly requested scopes and enforce design system requirements on visual pages.

#### Scenario: Naming without a UI
- **WHEN** An agent selects creative at design
- **THEN** The workflow recommends broccoli-antialgorithm without adding ui

#### Scenario: Scroll-driven or explanatory page
- **WHEN** An agent starts a feature with landing or visualize
- **THEN** The workflow adds ui and requires --ds. At design it recommends broccoli-scrolltide or broccoli-visualize respectively, plus design system and accessibility guidance

#### Scenario: Existing interface
- **WHEN** An agent selects only ui or api
- **THEN** The workflow omits the three creative skills from recommendations

#### Scenario: Generation
- **WHEN** The generator creates a project
- **THEN** It includes all three adaptations, their metadata, and licenses, while source snapshots, external scripts, builds, and media stay out

### Requirement: Upstream at repository root
The skills:updates command SHALL compare the root tree SHA for path `.` and check whether SKILL.md exists.

#### Scenario: New commit with unchanged files
- **WHEN** The commit changes but the tree and license are identical
- **THEN** The check reports current

#### Scenario: Content changes
- **WHEN** The tree changes and root SKILL.md still exists
- **THEN** The check reports changed and the tree SHA

#### Scenario: Entry point removed
- **WHEN** The root no longer contains SKILL.md
- **THEN** The check reports missing
