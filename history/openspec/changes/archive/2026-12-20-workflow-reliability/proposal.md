## Why

Feedback identified three verification runs disturbed by concurrent edits, repeated missing Cargo setup and a shortage of explanations for recurring problems.

## What Changes

- Create a task worktree by default for implementation on a committed branch. Retire clean managed trees after completion and a confirmed merge.

- Run workflow verification on an isolated Git candidate, preserve exact acceptance checks and support projects before the first commit.
- Check Node, pnpm, Rust and Cargo before expensive checks and report recovery steps.
- Capture structured observations from agents and prompt for them at relevant workflow events.

## Capabilities

### Modified Capabilities

- `workflow-feedback` extends local verification evidence and agent observations.

## Impact

Shared scripts, package commands, generated files, tests and guidance change. No external services or project migrations are needed.
