# Rust-first project standard

## Goal

Give new Broccoli projects an enforced Rust default for backend services, CLI programs, internal tooling and quality gates. Help existing project owners assess migration cost.

## Why

The starter uses Rust for its backend. Contributors need early feedback when new tools or checks depart from that choice. Existing projects need a way to assess the benefit while preserving coverage and local decisions.

## Approach

Publish enforced paths and detection limits in the product instructions and architecture. Ship a dependency-free Rust test through the template manifest in the existing Cargo test lane. Require a documented exception for each covered non-Rust source file. Preserve React, Vite and browser tests. Compare elapsed time and coverage before recommending migrations.

### Scenario: Generated project runs Rust policy in CI

Generate a fresh starter. Its locked Cargo workspace test runs the policy and passes with TypeScript web files and Playwright tests present. Full generated CI still exercises web and browser checks.

### Scenario: Non-Rust source requires a documented exception

Add a covered non-Rust implementation file for each of backend, CLI, tooling and quality gates. Cargo reports each uncovered path and remediation. An exact-path exception clears only its file. Removing the other violations restores success. Wildcards, traversal and empty rationales fail.

### Scenario: Existing project assessment preserves local choices

Apply the adoption checklist to a disposable mixed-stack example. Record each component's language, proposed disposition, rationale and check cost or unknown measurement. Verify that the assessment leaves files, gates and dependencies unchanged.
