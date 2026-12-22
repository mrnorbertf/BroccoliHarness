## ADDED Requirements

### Requirement: Mixed-model comparison

Reports SHALL identify trials by policy, record models per session and preserve historical single-model comparisons.

#### Scenario: Mixed planning costs count each session at its own rate

- **WHEN** a report compares matched trials with Sol planning and Astra execution against plain Astra
- **THEN** it verifies policy and session labels against stage assignments, rejects inconsistencies and retains all existing matching controls
- **AND** it prices each session once at its own model rate including failed attempts and divides total estimated cost by accepted results only
- **AND** missing usage leaves affected estimates unknown and zero acceptances leave cost per accepted result unavailable
