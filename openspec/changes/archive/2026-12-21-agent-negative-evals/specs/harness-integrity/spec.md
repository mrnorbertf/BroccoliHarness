## ADDED Requirements

### Requirement: Independent agent failure evaluation
Harness CI SHALL exercise the generated workflow and report false acceptance and valid delivery separately using independent checks.

#### Scenario: Faulty deliveries are measured
- **WHEN** a simulated agent submits incomplete work, weakens a test, invents a review, loses a requirement on resume or reuses stale evidence
- **THEN** CI checks the workflow outcome and independently detects each fault, failing on unexpected outcomes or infrastructure errors

#### Scenario: Valid deliveries survive interruption
- **WHEN** a Solo task is completed directly or after a fresh session restores missing coverage
- **THEN** both candidates pass independent behavior checks and reach Done without extra developer actions
