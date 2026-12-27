## ADDED Requirements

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
