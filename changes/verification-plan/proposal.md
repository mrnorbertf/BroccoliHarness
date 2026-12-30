# Plan checks before implementation

## Goal

A developer can inspect how each acceptance criterion will be exercised before editing code, then see how verification changed when the final diff became known.

## Why

File hints, approved scenarios and actual suite selection currently live in different stages. A smaller diff may change the suite selection but cannot cancel an agreed outcome.

## Approach

Keep the early plan in the task checkpoint. Record the actual selection and its reason per verification attempt. Show the plan and differences in the report. Keep the existing test and evidence requirements authoritative.

### Scenario: Map each criterion before implementation

- Fixture: A proposal with two scenarios and explicit test inputs.
- Evidence: The implementation checkpoint contains both checks, fixtures and expected results.

### Scenario: Reconcile checks without dropping criteria

- Fixture: A task with broad file hints, a narrower diff and a forced full retry.
- Evidence: The report explains both changes and retains both accepted criteria.
