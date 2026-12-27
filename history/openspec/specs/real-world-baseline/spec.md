# real-world-baseline Specification

## Purpose

Measure the overhead and evidence available in existing local workflow histories while protecting private project data.

## Requirements

### Requirement: Anonymous workflow baseline

The harness SHALL measure local workflow cohorts using fixed aggregate fields and SHALL keep project paths, task identifiers and journal text out of output.

#### Scenario: Aggregate workflow timing and evidence without private identifiers

- **WHEN** the collector reads valid workflow checkpoints, feedback and optional usage
- **THEN** it reports elapsed, blocked, measured verification and other time, with activity and evidence counts
- **AND** it excludes private strings and leaves inputs untouched

#### Scenario: Show gaps in baseline coverage

- **WHEN** timing or optional inputs are absent or unusable
- **THEN** it exposes coverage and unavailable measurements without imputing time or usage
