# plain-evaluation Specification

## Purpose

Measure the cost of producing an independently accepted result with plain Codex and compare it against matched workflow runs.

## Requirements

### Requirement: Isolated plain Codex baseline

The `plain-evals` CLI SHALL evaluate the common `mode-evals` brief in an isolated checkout with an independent acceptance check.

#### Scenario: Plain Codex uses the matching isolated task and hidden checks

- **WHEN** an evaluator runs a plain baseline for a mode evaluation case
- **THEN** the runner SHALL record fingerprints for the starting inputs, shared task prompt and hidden checks, together with the model and effort
- **AND** it SHALL use a fresh Codex session with Astra at low effort and no workflow
- **AND** the evaluator SHALL keep the checks outside the candidate workspace, confirm they fail on the starting inputs, and require them to pass on the submitted candidate
- **AND** it SHALL allow at most one correction for a confirmed candidate defect and SHALL exclude invalid or failed cases from acceptance

### Requirement: Comparable cost per accepted result

The report SHALL compare acceptance under matched primary checks across plain Codex, Solo, Auto and Team, and retain workflow delivery as a separate outcome.

#### Scenario: Cost includes unsuccessful effort and separates workflow delivery

- **WHEN** results are reported for comparable cases
- **THEN** the report SHALL count accepted cases under the matched primary checks and show workflow delivery separately
- **AND** elapsed time and observed uncached input, cached input and output tokens SHALL account for failed and superseded work as well as accepted work
- **AND** the report SHALL distinguish credit estimates derived from observed usage from billed cost and leave cost unavailable when the corresponding observations are incomplete
- **AND** cost per accepted result SHALL use all measured effort in its numerator and accepted results in its denominator, with no value when costs are incomplete or no result was accepted

### Requirement: Stage and role effort in matched evaluations

Matched cohort reports MUST attribute recorded session time, tokens and credits to the stage and role where each session incurred the effort. Each session MUST contribute once regardless of its outcome. Unavailable measurements MUST be reported as unknown. Effort collection and reporting MUST keep hidden verdicts out of agent-facing inputs.

#### Scenario: Stage costs include superseded and declined sessions once

- **WHEN** a matched evaluation records accepted, superseded and declined sessions, including a session with an unavailable cost measurement
- **THEN** each session contributes its measured effort exactly once to its stage and role, and the unavailable measurement remains unknown
- **AND** agent-facing inputs exclude hidden verdicts

### Requirement: Mixed-model comparison

Reports SHALL identify trials by policy, record models per session and preserve historical single-model comparisons.

#### Scenario: Mixed planning costs count each session at its own rate

- **WHEN** a report compares matched trials with Sol planning and Astra execution against plain Astra
- **THEN** it verifies policy and session labels against stage assignments, rejects inconsistencies and retains all existing matching controls
- **AND** it prices each session once at its own model rate including failed attempts and divides total estimated cost by accepted results only
- **AND** missing usage leaves affected estimates unknown and zero acceptances leave cost per accepted result unavailable
