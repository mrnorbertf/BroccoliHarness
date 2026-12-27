## ADDED Requirements

### Requirement: Diagnose and retry replay QA failures

The mode evaluator SHALL retain bounded, private diagnostics for explicit verification QA declines and SHALL accept a diagnostic as correction context only for a fresh, matching retry. Acceptance SHALL require fresh independent evidence on the retry candidate and all existing verification gates.

#### Scenario: Capture a private QA failure diagnostic

- **WHEN** verification QA explicitly declines a candidate and gives a safe failed check and cause
- **THEN** the local retry record contains bounded versions of the check and cause and identifies the originating failed attempt and its controls
- **AND** missing, unsafe, or unusable fields are represented as unavailable, with no inferred rationale
- **AND** the normal replay report keeps the failure classification and excludes diagnostic prose and raw QA output

#### Scenario: Retry the reported QA objection on a fresh candidate

- **WHEN** the coordinator explicitly retries a matching failed attempt with a usable failed check
- **THEN** the evaluator starts a fresh isolated run and supplies only the scoped correction to the implementer
- **AND** independent QA receives a neutral instruction to repeat the original check against the retry candidate, with the prior verdict and rationale excluded
- **AND** the retry remains failed unless fresh QA confirms the original check and the candidate meets every existing acceptance gate

#### Scenario: Reject stale retry controls and preserve existing replay reports

- **WHEN** a retry references an ineligible attempt or its task, mode, input, shared prompt, grader, model, or effort differs from the retry's current controls
- **THEN** the coordinator rejects the retry before using its diagnostic or launching agents
- **AND** reports still evaluate older rows without a diagnostic and the existing three cases across Solo, Auto, and Team under their original controls, while identifying assisted retries separately
