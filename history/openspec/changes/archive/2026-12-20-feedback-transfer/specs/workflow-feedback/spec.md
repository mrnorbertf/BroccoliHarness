## ADDED Requirements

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
