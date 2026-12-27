## ADDED Requirements

### Requirement: Durable stage execution
The runner SHALL dispatch scoped work and retain evidence without replacing existing gates.

#### Scenario: Reconstruct the next stage
- **WHEN** a stage supplies accepted evidence
- **THEN** the next worker receives a fresh card with the goal and accepted dependencies

#### Scenario: Reject stale work
- **WHEN** a required input changes before dispatch
- **THEN** the runner refuses to accept it as current evidence

Additional recovery case
- **WHEN** a worker exits without a validated result
- **THEN** a repeat invocation refuses automatic replay

Additional routing case
- **WHEN** the default policy routes medium feature work
- **THEN** it selects Double and preserves the reviewer gate
