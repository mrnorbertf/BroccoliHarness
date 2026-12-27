## ADDED Requirements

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
