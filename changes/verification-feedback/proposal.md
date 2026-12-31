# Verification feedback

## Goal

Show how failures recover and how much verification time retries consume per delivered result.

## Why

Raw attempt totals hide repeated failures, reuse and parallel execution. Guessing from logs can leak private details and misdirect fixes.

## Approach

Extend the local baseline with anonymous attempt links, bounded cause labels, measured wall time and regression suggestions for human review.

### Scenario: Trace recoveries

- Fixture: Repeated labeled failures, unrelated passes, missing confirmation and private notes.
- Evidence: Match the next success in the same lane, preserve uncertainty, suggest recurring cases and omit private details.

### Scenario: Measure retries

- Fixture: Overlapping delivered tasks with failed retries, reused steps and incomplete clocks.
- Evidence: Count overlapping intervals once, exclude historical durations and expose missing observations.
