# Design

## Context

The harness uses `pnpm-lock.yaml` for frozen installs and runs Workspace build and test commands through its check inventory. The generated Rust workspace has a locked backend health test. The existing Cargo retry store applies to focused task verification.

## Goals / Non-Goals

**Goals:** Measure fresh worker restore overhead and subsequent commands. Check lockfile and toolchain compatibility, parallel isolation and output parity.

**Non-Goals:** CI adoption, remote store integration, and changes to product checks.

## Decisions

- A local runner stages disposable worker directories from checked-in inputs under a temporary root. The pnpm lane times an empty-store frozen install against a snapshot copied into a private store followed by a frozen offline install. Both run Workspace build and tests and compare bundle hashes and test summaries.
- The Cargo lane uses the generated Rust workspace and equivalent private dependency downloads per worker. It times an offline locked test against empty and restored target directories and compares passing test identities. Include a source edit to exercise Cargo's freshness checks.
- Key snapshots by repository, platform, architecture, observed toolchain and lockfile. For build artifacts also include the command configuration, target and relevant build environment. Exercise compatibility misses and run concurrent workers with separate writable directories. Report wall time and bytes for each condition without using timings as an adoption threshold.

## Risks / Trade-offs

Cold pnpm installs depend on registry availability. Record failed or unavailable runs explicitly. Cargo may rebuild artifacts after restoring to a fresh path. Preserve timestamps during restoration and report actual reuse and end-to-end time. Local copies model only local restoration.
