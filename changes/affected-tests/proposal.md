# Select checks from a Git comparison

## Goal

Give developers a short, explained test run for a product change.

## Why

Selecting a single module by hand can miss a failure in a downstream consumer.

## Approach

Use the root package’s `broccoliImpact` map and the existing module inventory. Include committed, staged, unstaged and untracked files from an ancestor commit. Run full CI on uncertain comparisons or coverage. This development command does not grant workflow acceptance.

### Scenario: Select transitive consumers

- Fixture: A three-module chain, an unrelated module and a seeded failure in the last consumer.
- Evidence: Select the dependency and both consumers, explain why, skip the unrelated module and detect the same regression as full CI.

### Scenario: Cover shared contracts and deletions

- Fixture: Remove an owned file, move a file and change a contract with multiple owners.
- Evidence: Include the removed path, both sides of the move and each contract consumer. Compare the selected results with full CI.

### Scenario: Fall back to full CI

- Fixture: Unknown paths, missing or invalid ownership and unavailable history.
- Evidence: Explain the fallback before dispatch and preserve the full result. Measure time saved and count missed failures on the same inputs.
