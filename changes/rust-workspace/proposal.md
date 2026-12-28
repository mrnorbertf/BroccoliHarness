# Complete the Rust migration

## Goal

Run the Workspace backend and all Harness and Workspace tests in Rust while preserving browser, project and package compatibility.

## Why

The owner requires one native implementation and native test ownership regardless of short-term timing variance. Existing sessions and projects must keep working.

## Approach

Port the HTTP server, coordinator, project adapter, journal and Codex client. Preserve launch syntax, data formats and access limits. Exercise real runtime boundaries from Cargo, retain all previous outcomes and compare full CI wall time and CPU.

### Scenario: Authenticate a Workspace action without widening access

Accept private loopback sessions and authenticated same-origin JSON. Reject invalid host, origin, token, invalid payloads and stale writes without changing files.

### Scenario: Recover a Workspace run without duplicate writes

Preserve journal state on restart and reject conflicting replays. An interrupted write remains blocked until resolution. Require successful verification and owner acceptance before releasing dependencies.

### Scenario: Run equivalent coverage from Cargo

Exercise the native backend, package consumers and browser journeys through Rust tests and preserve historical scenarios. Record full CI timings.

### Scenario: Recover preflight after missing tool

With a required tool missing, preflight rejects the check without writing its marker. Restoring the tool lets the check run and write the marker.

### Scenario: Keep local work after opt out

Start a task with isolation disabled. Verify the stage and checkpoint in the original checkout and confirm the Git worktree list is unchanged. Separately exercise roadmap lock failure and recovery.

### Scenario: Compare Workspace runner outcomes

From identical disposable projects, run the same workflow operations through JavaScript and Rust. Compare successful and rejected calls and persisted state. Repeating a start cannot create another task or advance its stage. Measure both backends with the Workspace suite and record limitations.
