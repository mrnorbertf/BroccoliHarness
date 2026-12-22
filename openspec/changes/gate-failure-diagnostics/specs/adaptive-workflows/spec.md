## ADDED Requirements

### Requirement: Diagnose reviewer and contract gate declines

The mode evaluator SHALL retain bounded private diagnostics for explicit reviewer and contract declines. A usable diagnostic SHALL include an actionable allowlisted cause and check identifier and MAY include a valid index into the current acceptance criteria. The evaluator SHALL preserve existing report compatibility and SHALL keep private diagnostics and raw gate output out of public reports.

#### Scenario: Reviewer and contract declines retain bounded diagnostics

- **WHEN** a reviewer or contract gate explicitly declines with an allowlisted cause, a recognized failed check, and optionally a valid acceptance criterion index
- **THEN** the local record retains those bounded fields with the originating attempt and controls
- **AND** public reports preserve their failure classification and omit private diagnostics, free-form rationale, and raw gate output
- **AND** older records without diagnostic fields remain readable
- **AND** malformed or unavailable diagnostics leave the decline blocked and supply no recovery instructions

### Requirement: Recover missing gate evidence on the same revision

The mode evaluator SHALL allow at most one evidence recovery attempt for a decline solely due to missing evidence. The evaluator SHALL resolve that evidence through the existing trusted probe under the original controls and rerun the declining gate on the same candidate revision. A malformed, stale, failed, or unresolved recovery SHALL leave the gate blocked. All existing checks, role boundaries, independent review, and CI requirements SHALL remain in force.

#### Scenario: Evidence recovery repeats the declining gate on the same revision

- **WHEN** a reviewer or contract gate declines solely because a recognized check lacks evidence that the trusted probe can collect under the original controls
- **THEN** the evaluator makes at most one recovery attempt, retains the original decline, and uses valid evidence from the probe to repeat the declining gate on the same revision under the same controls
- **AND** the gate remains blocked if the evidence or diagnostic is unresolved or malformed, the revision or controls have changed, or the rerun fails to approve
- **AND** acceptance still requires every existing check and all required independent review and CI
