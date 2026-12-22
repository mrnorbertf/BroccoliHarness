# Proposal

## Why

Earlier matched evaluations measured the cost of accepted fixes on reduced replays. Full project snapshots are needed to measure candidate quality and capture product CI outcomes under the conditions where developers use the Harness.

## What Changes

- Define a reproducible full-project measurement method across plain Codex, Solo, Auto and Team. Keep reduced fixtures for fast regressions.
- Pilot the method on historical snapshots starting at the parents of personalOS `2c1231a` and FilmSpec `21f3906`. Hold out the historical fixes and independent acceptance evidence. Preserve the full source tree and match starting inputs across arms.
- Publish the method and first observed results in `docs/product-outcomes.md`. Show missing evidence, unresolved CI failures, unavailable usage and other unknown measurements explicitly. Report the pilot's limits and defer repeated comparisons and longitudinal conclusions.

## Capabilities

### New Capabilities

- `product-outcome-evaluation` defines acceptance, matching and effort accounting for full-project comparisons.

### Modified Capabilities

None.

## Impact

The evaluation uses isolated project copies and evaluator-owned evidence. Product repositories and existing reduced-fixture evaluation behavior are outside the change scope.
