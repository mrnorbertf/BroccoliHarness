## ADDED Requirements

### Requirement: Application scope matches the candidate
A declared application task with a reliable Git comparison SHALL NOT satisfy verification with only documentation, planning artifacts or an empty change, even when full CI is requested.

#### Scenario: Missing implementation
- **WHEN** a web feature changes only README and submits nonempty design and verification notes
- **THEN** verification identifies the missing implementation and delivery remains unavailable

#### Scenario: Documentation work
- **WHEN** a documentation task without application scope changes only Markdown
- **THEN** the existing documentation checks can satisfy verification

#### Scenario: Recovery
- **WHEN** the candidate gains implementation changes and verification is retried
- **THEN** the selected checks run against the revised candidate
