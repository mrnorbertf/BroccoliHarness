# project-extensions Specification

## Purpose

Keep project-specific workflows and checks independent of managed upgrades.

## Requirements

### Requirement: Additive project policy

Generated projects SHALL load scoped extension inputs without weakening base requirements.

#### Scenario: Dispatch a project stage
- **WHEN** a scoped workflow adds an owner and skill
- **THEN** the reconstructed stage contains project guidance and the inherited route retains verification

#### Scenario: Reject changed core
- **WHEN** a managed file has local changes before upgrade
- **THEN** the CLI refuses the update without altering the project
