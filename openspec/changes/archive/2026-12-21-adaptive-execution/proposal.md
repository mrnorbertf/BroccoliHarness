## Why

Workflow records need to show how the planner's recommendation compares with the selected execution plan and which usage measurements are available. Stacked changes need ownership-aware risk assessment, and verification retries need to avoid repeated work while preserving the integration gate.

## What Changes

- Record the planner's recommendation and rationale automatically before applying explicit start overrides. Continue to load earlier workflow records.
- Distinguish task-owned changes from inherited upstream changes after a rebase. Verify the composed candidate for integration.
- Report observed model use, tokens, cached tokens, waiting and execution duration, and cost where provided. Mark absent values and keep raw transcripts out of workflow evidence.
- Reuse eligible successful focused checks during verification retries. Run full CI before integration.

## Capabilities

### Modified Capabilities

- `adaptive-workflows` covers planner provenance, task-owned scope across rebases, observed execution metrics, and verification retry eligibility.

## Impact

Harness workflow startup, checkpoints, reports, and verification, including the corresponding tooling for generated projects.
