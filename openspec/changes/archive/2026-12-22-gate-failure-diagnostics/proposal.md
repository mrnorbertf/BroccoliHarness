## Why

Reviewer and contract declines can leave operators without a safe way to identify the blocked check. When a decline is solely due to missing evidence, the evaluator can collect that evidence and ask the declining gate to repeat its check on the same revision.

## What Changes

- Record bounded, private diagnostics for reviewer and contract declines.
- Permit one same-revision evidence recovery through the existing trusted probe.
- Preserve existing gate authority and report compatibility.

## Capabilities

### Modified Capabilities

- `adaptive-workflows` gains decline diagnostics and same-revision evidence recovery for reviewer and contract gates.

## Impact

The mode evaluator gains optional local diagnostics and a bounded recovery path. Existing checks, role boundaries, independent review, and CI requirements continue to apply.
