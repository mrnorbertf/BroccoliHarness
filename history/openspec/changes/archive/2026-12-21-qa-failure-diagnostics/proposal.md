## Why

Four workout attempts in the execution-cost replay passed the held-out check and stopped at `verify-qa-declined`. The reports kept the classification and test counts, so a later attempt had no record of the objection to address.

## What Changes

- Capture a bounded, private diagnostic when verification QA explicitly blocks a replay. Record which check failed and the stated cause when available.
- Allow an explicit retry from the matching failed attempt. Give the implementer a scoped correction and require independent QA evidence for the original check on the new candidate.
- Reject stale retry inputs and keep assisted retries identifiable in replay results.

## Capabilities

### Added Capabilities

None.

### Modified Capabilities

- `adaptive-workflows` adds QA failure diagnostics and controlled retries to the local mode evaluator.

## Impact

The change affects the opt-in mode evaluator, its tests, and the local replay guide. Existing reports, approval rules, and generated projects remain compatible.
