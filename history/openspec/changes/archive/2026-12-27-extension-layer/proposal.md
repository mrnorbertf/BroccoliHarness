## Why

Consumer guidance and check profiles currently share files with the upstream runner, making refreshes difficult to audit.

## What Changes

Load project-owned workflows, skills, roles and npm checks from .broccoli. Generate and upgrade a bounded list of core files.

## Capabilities

### New Capabilities
- `project-extensions` separates project inputs from an upgradeable runtime.

## Impact

Generated clients, planner, task cards, check inventory, CLI and FilmSpec adoption. Existing four route IDs and manual paths continue to work.
