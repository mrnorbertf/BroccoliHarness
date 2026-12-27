## Why

Workflow handoffs and repeat evaluations often reload stable context. Verification retries and repeat runs also spend time on work that can be reused safely. Measure those costs while preserving independent acceptance and the full integration gate.

## What Changes

- Reuse bounded, scoped context across real handoffs and mode evaluations. Refresh changed evidence before making decisions and preserve independent acceptance verdicts.
- Prioritize failed CI lanes on retry and keep independent expensive lanes eligible to run concurrently. Require every final CI check.
- Offer opt-in Cargo artifact reuse within a task, with isolated verification and a safe fallback.
- Cache immutable synthetic fixture inputs and give each run a separate writable copy. Invalidate changed inputs and recover from corrupt entries.
- Repeat the same three historical tasks in Solo, Auto, and Team. Record observed timing and tokens, controls, failures, and independently accepted outcomes. Identify unavailable measurements explicitly.

## Capabilities

### Modified Capabilities

- `adaptive-workflows` covers scoped context reuse, CI retry scheduling, isolated Cargo artifact reuse, and synthetic fixture input caching.

## Impact

The change affects workflow handoffs, verification, and evaluation tooling in the harness. Existing generated projects and workflow records remain compatible. Product repository changes are outside scope.
