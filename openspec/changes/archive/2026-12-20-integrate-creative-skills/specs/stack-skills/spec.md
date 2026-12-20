## ADDED Requirements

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
