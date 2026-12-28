# Migrate Harness tests to Rust

## Goal

Reduce Harness test cost for contributors. Start with roadmap selection and validation and retain coverage of CLI and generated projects.

## Why

One roadmap test took 3.69 seconds with 16 direct child launches. The standard Harness CI does not explicitly run the native suite.

## Approach

Use temporary fixtures and direct Rust calls. Retain generation, exit status, output, compatibility and workflow write checks at process boundaries. Compare child launches and elapsed time under comparable conditions.

### Scenario: Eligible goals and legacy dependencies

Select only eligible Next goals for current and legacy syntax without changing roadmap bytes.

### Scenario: Invalid roadmaps fail without writes

Reject duplicate IDs, missing dependencies, cycles, duplicate sections and empty prerequisites. Preserve the input.

### Scenario: CLI and native failures surface in CI

Keep a generated project's first goal visible through the CLI. Full Harness CI runs native tests and fails if they fail. Keep workflow integration checks.

## Completion criteria

Cover native Harness behavior across planning, workflow, verification and distribution in Rust. Keep exercises of JavaScript implementations, real CLI processes, Git, packaging and browser contracts at their boundaries. Inventory remaining suites. Compare full CI against 7d84492 on the same host with fresh checkout build outputs and locked dependencies. Report elapsed time and step timings and identify any gaps.
