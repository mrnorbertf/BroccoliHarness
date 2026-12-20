# verification-performance Specification

## Purpose

Reduce repeated local work for agents while retaining full integration checks and visible evidence.

## Requirements

### Requirement: Proportionate verification
The harness and generated projects SHALL select checks from changes since the task started, including local files, and require complete CI for integration.

#### Scenario: Narrow change
- **WHEN** a managed task edits ordinary documentation only
- **THEN** verification validates documentation without running a product build and labels the result as focused

#### Scenario: Uncertain or sensitive changes
- **WHEN** the comparison is unavailable, a dependency or public contract changes, or scope is unknown
- **THEN** verification runs full CI and fails delivery on error

### Requirement: Accountable reuse
The workflow SHALL record elapsed time and steps, and reuse only successful focused checks for identical inputs.

#### Scenario: Unchanged candidate
- **WHEN** the lead verifies the same isolated focused candidate and environment
- **THEN** the report identifies reused steps and the monitor exposes the breakdown by keyboard

#### Scenario: Changed candidate
- **WHEN** files or verification inputs change after focused checks
- **THEN** previous results cannot satisfy verification
