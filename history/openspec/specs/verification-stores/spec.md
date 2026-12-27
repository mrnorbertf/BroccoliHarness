# verification-stores Specification

## Purpose

Provide reproducible local evidence about restoring verification stores on fresh workers before considering adoption.

## Requirements

### Requirement: Measure and validate isolated verification stores

The harness SHALL provide an opt-in pilot that evaluates dependency stores and build artifacts independently with current locked installs and verification commands.

#### Scenario: Compare cold and restored stores with output parity

- **WHEN** an operator runs the pilot against fresh worker directories
- **THEN** it separately compares an empty pnpm store against a restored pnpm store and an empty Cargo target against a restored target with equivalent downloads
- **AND** it records tool and workload identities, restore time, workload time, total time, snapshot size and observed parity
- **AND** it reports unavailable or failed samples distinctly from successful timings.

#### Scenario: Reject incompatible snapshots and isolate parallel workers

- **WHEN** the lockfile or toolchain identity changes or two pilot workers run concurrently
- **THEN** incompatible snapshots produce misses and workers use separate writable stores and outputs
- **AND** successful verification uses outputs produced or validated by the current commands.
