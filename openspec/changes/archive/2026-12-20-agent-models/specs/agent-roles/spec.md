## ADDED Requirements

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
