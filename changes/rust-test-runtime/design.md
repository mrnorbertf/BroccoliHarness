# Native Harness tests

[Proposal](proposal.md)

## Execution and evidence

Run the locked Cargo suite once in the Harness check batch alongside the Node and Workspace suites. Use the existing Rust tests result name and Cargo reporter so deployed verifiers can match scenario titles. Require successful exit, a passing test and a fresh result row. Keep both the native and JavaScript check inventories consistent. The standalone Cargo command remains available. Remove the nested Cargo invocation and duplicate subprocess run of acceptance-proof.

## Test ownership

Domain tests call their Rust owners directly with isolated temporary roots. Cargo integration tests under `.agents/cli/tests` exercise the real binary via `CARGO_BIN_EXE_broccoli`. They belong to the Harness checkout and depend on generator fixtures, so the product manifest excludes them. Rust unit tests in existing shared modules compile only for tests.

| Previous Node suites | Native coverage |
| --- | --- |
| agent-capacity | capacity integration tests for concurrent claims, queue order, cancellation and stale state |
| application-proof, scenario-evidence | verification/application, verification/evidence and artifacts |
| cards, extensions | workflow/cards and plan |
| feedback-collect, feedback-transfer | feedback integration tests and feedback unit tests for invalid inputs |
| legacy-boundary, roadmap | roadmap unit and integration tests |
| plan, planning-model | plan unit tests and planning integration tests |

The remaining Node files exercise the following boundaries. Some combine multiple contracts.

| Boundary | Suites |
| --- | --- |
| Workflow and generated CLI processes, recovery, Git and rollback | acceptance-proof, adaptive-execution, adaptive-runtime, adaptive-verification, agent-negative-evals, artifacts, check-runner, feedback-lessons, harness, integrity, preflight, qa-recovery, roles, rust-cli, scenario-cli, skills, stage-runtime, task-worktree, upgrade, verification-workflow |
| Adoption, npm and installation | adopt-checks, cli, extension-checks, interactive-install, modular-install, npm-adoption |
| JavaScript services, reporters, configuration and browser fixtures | dashboard, design, download-design, rebase-scope, role-updates, test-results, ui-capture, verification-plan, verification-stores, verify-candidate, workspace-adaptive |
| JavaScript evaluation, model fixtures and reports | adaptive-evals, codex-executor, cost-report, fixture-cache, gate-failure-diagnostics, mode-evals, mode-evidence, mode-recovery, pilot-workflow, plain-evals, planning-replay, product-outcomes, project-knowledge-index, real-world-baseline, team-stage-cost |

The evaluation coordinator resolves the CLI once per trial and invokes it directly for project creation, planning and workflow operations. Keep the explicit JS selection and run the project’s own acceptance command. Package tests exercise the release binary and JavaScript distribution separately.

## Compatibility

Check event identity under the writer lock before rejecting a transition at its new stage. Reject conflicting payloads and stale new IDs. Recovery must explicitly select full CI and cannot approve an unchanged defective revision. UI scope requires proposal and UX documents as in the JS runner. No checkpoint schema or package command changes.

## Measurement and recovery

Compare full CI at 7d84492 and the candidate on one machine with fresh targets and the same lockfiles. Report elapsed time separately from concurrent step timings. Record failed runs separately. Compare the initial roadmap test against the in-process selection and validation cases plus the remaining process boundary. Restore the previous suites and runner inventories together on rollback. Preserve old checkpoint data.
