# product-outcome-evaluation Specification

## Purpose

Measure accepted product changes and the effort needed to produce them across matched trials on full historical project snapshots.

## Requirements

### Requirement: Independent product acceptance

The evaluation SHALL require verified passing results from independent held-out checks, blinded quality review, and trusted product CI, each bound to the submitted candidate. It SHALL report workflow delivery separately from product acceptance.

#### Scenario: Accept a matched candidate only with complete independent evidence

- **WHEN** the evaluator assesses candidates from matched plain Codex, Solo, Auto and Team runs
- **THEN** the evaluation SHALL classify a candidate as accepted only when all three sources pass on the submitted snapshot
- **AND** a decisive product failure SHALL yield a rejected outcome, while missing or inconclusive evidence without a decisive failure SHALL yield an incomplete outcome
- **AND** hidden checks and the historical fix SHALL remain outside agent inputs, and the reviewer SHALL receive the candidate without its arm label or workflow verdict

### Requirement: Matched and valid comparison runs

The evaluation SHALL compare four arms on the same task and full starting snapshot with the same brief and independent acceptance protocol, and SHALL identify the execution policy used by each arm.

#### Scenario: Reject invalid or unmatched comparison runs

- **WHEN** a comparison contains invalid records, duplicate runs or attempts, mismatched starting inputs or acceptance protocols, or an incomplete set of comparison arms
- **THEN** the evaluation SHALL identify the problem and exclude the affected comparison from matched totals
- **AND** acceptance evidence from an unrelated or superseded snapshot SHALL be ineligible

### Requirement: Effort per accepted product result

The report SHALL expose observed usage, elapsed time and developer effort by arm, accounting for failed and superseded work as well as successful work. It SHALL distinguish estimated cost derived from measured usage from billed cost, and show measurement gaps explicitly.

#### Scenario: Report cost and elapsed time per accepted result

- **WHEN** a valid matched comparison includes accepted runs, failures and retries
- **THEN** each measured attempt SHALL contribute effort once, and the report SHALL divide each arm's total cost and elapsed time by its accepted result count
- **AND** zero acceptances SHALL leave both ratios unavailable, and unknown usage or elapsed time SHALL leave the affected ratio unavailable without substituting zero
