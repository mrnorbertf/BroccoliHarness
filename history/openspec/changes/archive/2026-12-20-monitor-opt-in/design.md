## Context

See [the approved architecture](../../../../../docs/monitor-workspace.md). The service runs outside the product. It reads the selected project and invokes its own workflow CLI only after an authenticated action.

## Goals / Non-Goals

Support one local developer with explicit project trust. Remote hosting, publishing, billing and user administration are outside scope.

## Decisions

Use a loopback origin and a random per-session bearer capability. Persist requests, task versions, conversation and reservations in a private SQLite journal. Only the adapter starts agents. Keep an interrupted attempt visible until reconciled. Use a separate worktree per parallel writer and integrate candidates serially against a checked base.

## Risks / Trade-offs

A process exit does not prove cancellation. Require manual reconciliation for ambiguous attempts. A trusted checkout can execute its own project scripts. Preserve work and stop queuing on disconnect from the service process.

## Migration Plan

Opt in by building and launching the companion. Stop it and retain existing workflow files to return to the CLI.
