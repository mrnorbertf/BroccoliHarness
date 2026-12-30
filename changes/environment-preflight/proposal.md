# Environment preflight

## Goal

Discover missing verification inputs before installing dependencies and prevent another checkout’s compiled paths from leaking into tests.

## Why

Two worktrees built the same Cargo probe against one target. Both executables printed the first manifest directory. A private target printed the second directory correctly.

## Approach

Retain tool probes. Check free space on the temporary volume and compare direct fixture reads with the isolated candidate. Isolate path-sensitive Cargo builds without deleting shared output.

### Scenario: Protect isolated checks

Reject a low disk budget or a referenced local fixture omitted from the candidate. Allow tracked fixtures. A path-sensitive Rust builder must run in its own checkout even when a shared target was requested.
