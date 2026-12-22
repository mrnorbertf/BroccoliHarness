# Proposal

## Why

QA needs to see which acceptance criteria have evidence for the candidate it is about to verify. A failed verification should identify where the same task can resume while preserving the work and effort already recorded.

## What Changes

- Provide a bounded pre-verification handoff with criterion-level observations, source attribution and evidence gaps for the current revision.
- Connect live mode evaluation to workflow evidence through a trusted check adapter and preserve compatibility with historical reports and fingerprints.
- Recover a live task at verification for missing evidence or at implementation for a confirmed defect. Record failed effort and require fresh independent review and isolated full CI for acceptance.

## Capabilities

### New Capabilities

- `qa-recovery` covers revision-bound QA handoff and targeted workflow recovery.

### Modified Capabilities

## Impact

Workflow handoff, verification, and live mode evaluation in the harness and generated projects. Cost baselining is tracked separately.
