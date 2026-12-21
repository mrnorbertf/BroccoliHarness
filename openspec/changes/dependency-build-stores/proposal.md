# Proposal

## Why

Broccoli has local Cargo retry evidence and no measurements of dependency store or compiler artifact restoration on fresh workers. The roadmap calls for measuring their separate effects and checking correctness before any adoption decision.

## What Changes

- Add a reproducible harness pilot comparing an empty pnpm store with a restored store and an empty Cargo target with a restored target.
- Record restoration overhead, workload results, compatibility misses and parallel worker isolation.

## Capabilities

### New Capabilities

- `verification-stores` covers isolated dependency and build store measurements.

### Modified Capabilities

None.

## Impact

The pilot runs against the harness Workspace and a disposable generated Rust workload. Production CI and generated verification defaults stay as configured.
