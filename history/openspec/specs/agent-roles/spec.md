# agent-roles Specification

## Purpose
Define agent assignments, required checks, and the provenance of their instructions.

## Requirements

### Requirement: Roles and sources
The harness SHALL ship nine project roles with verifiable links to all upstream instructions.

#### Scenario: New product
- **WHEN** A product is generated
- **THEN** The product includes nine local TOML files, the registry, and licenses. Snapshots stay in the harness, and explorer and contract roles have read-only access

#### Scenario: Integrity failure
- **WHEN** A link to an upstream source is removed or a snapshot changes
- **THEN** The harness check fails offline

### Requirement: Role assignments
The workflow SHALL show the owner and applicable supporting roles and require the requested results from the current attempt.

#### Scenario: Repeat verification
- **WHEN** The contract role is required and the task returns to verify
- **THEN** Prior results and canceled assignments cannot satisfy the transition

#### Scenario: Compatibility
- **WHEN** An existing task opens without supporting roles
- **THEN** The stages and assignment requirements still apply

### Requirement: Upstream monitoring
The check SHALL distinguish changes to upstream role files, licenses, and unrelated files, and report the affected roles without altering their instructions.

#### Scenario: Update
- **WHEN** An upstream role changes
- **THEN** The report names the source and all associated roles and exits with code 2

#### Scenario: Source unavailable
- **WHEN** GitHub cannot be checked
- **THEN** The check reports an error and exits with code 1

### Requirement: Role execution settings
The harness SHALL ship nine roles with explicit model and model_reasoning_effort values and document how to choose them based on risk and cost.

#### Scenario: New project
- **WHEN** a user generates a product
- **THEN** each role has the same pair as in the harness and a local selection guide is available

#### Scenario: Configuration error
- **WHEN** only one field is present or the effort level is unknown
- **THEN** role validation fails and identifies the role

#### Scenario: Inheritance in an existing product
- **WHEN** a product role omits both fields
- **THEN** validation allows the role to inherit client settings
