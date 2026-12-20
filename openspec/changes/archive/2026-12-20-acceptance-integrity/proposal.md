## Why

The starter accepted a declared web feature after a README edit. A later task could start from a commit that lacked an accepted file. Both cases produced a misleading signal to the next agent.

## What Changes

- Reject empty or documentation-only candidates for declared application work when Git provides a reliable comparison.
- Check locally managed prerequisite revisions before recommending and starting dependent work.
- Preserve plain Markdown planning, manual history, documentation tasks and the separate merge decision.

## Impact

Shared CLI scripts, generated projects and Workspace dispatch. No new services, dependencies, roadmap syntax or checkpoint version.
