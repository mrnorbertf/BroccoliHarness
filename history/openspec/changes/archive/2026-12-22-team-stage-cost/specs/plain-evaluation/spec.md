## ADDED Requirements

### Requirement: Stage and role effort in matched evaluations

Matched cohort reports MUST attribute recorded session time, tokens and credits to the stage and role where each session incurred the effort. Each session MUST contribute once regardless of its outcome. Unavailable measurements MUST be reported as unknown. Effort collection and reporting MUST keep hidden verdicts out of agent-facing inputs.

#### Scenario: Stage costs include superseded and declined sessions once

- **WHEN** a matched evaluation records accepted, superseded and declined sessions, including a session with an unavailable cost measurement
- **THEN** each session contributes its measured effort exactly once to its stage and role, and the unavailable measurement remains unknown
- **AND** agent-facing inputs exclude hidden verdicts
