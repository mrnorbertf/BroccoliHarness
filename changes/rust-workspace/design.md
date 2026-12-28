# Rust test ownership and Workspace assessment

[Proposal](proposal.md) and [UX plan](ux.md)

1. Group Harness-only ports under `.agents/cli/tests/harness_flows.rs` with shared helpers in the adjacent harness_flows directory. Use a fresh temporary root per case, command-local cwd and environment, and CARGO_BIN_EXE_broccoli for CLI contracts. Preserve tagged task IDs as penultimate modules and normalized scenario titles as leaves. Use rust_workspace for the new acceptance tests. Confirm exit status, persisted effects, rejection and recovery before retiring Node equivalents. Retain JS-specific, package, browser and cross-runtime assertions.
2. In disposable projects compare JS and Rust start, duplicate rejection and persisted task identity and stage. Preserve worktree opt-out and confirm a failed start leaves the roadmap lock intact. Inspect status after an uncertain result. Never replay a transition solely because a reply is missing.
3. Alternate the same Workspace suite JS/Rust/Rust/JS. In the disposable copy change only the two subprocess targets in workspace/project.mjs, preserving arguments, cwd and exit handling. Compare outcomes before CPU and elapsed time. The experiment measures runner substitution. A full service rewrite and compatibility with older project runners remain unmeasured. Keep the shipped backend and unsupported-version guard unchanged.
4. Exercise affected suites, then full isolated CI. Compare per-gate and total costs against 642fa6b and the three controls. Revert test ports and restore Node coverage together on regression. No product module, new dependency, schema change or ADR required.

## Native Workspace delivery

The owner selected a complete port after the initial measurements. The historical assessment below records the baseline only.

Keep the public browser API, command syntax, private directory identity, session JSON, checkpoints and SQLite schema compatible. Compile the Workspace modules only in a Harness checkout. Bind the native HTTP listener to loopback, validate host, origin, token, payload size and type before mutation. Serialize changes through a coordinator owning the journal. Record intent before dispatch and commit outcomes and state together. Reject conflicting or interrupted retries. Poll worker events by attempt and keep uncertain writers blocked. Preserve budget, sandbox and approval controls, version gates, checkout isolation, integration and verification order.

Port project and Codex adapters with the coordinator. Switch launch and test commands after wiring native coverage. Exercise prior failures and recovery with temporary projects, private sessions and synthetic workers. Move test logic to Rust while exercising npm, browser and legacy modules through their actual runtime interfaces. Run focused Cargo cases and full isolated CI. On regression restore the previous server, test entry points and coverage together after stopping the writer. Keep the journal and inspect interrupted actions before retrying.

## Initial Workspace assessment

The backend consists of the HTTP server, journal, project adapter, Codex client and service in the five top-level Workspace modules (1,453 lines at 589e003). The service coordinates worker ownership, steering, checkpoints and acceptance across Git worktrees. The project adapter uses the selected project's workflow script. A global replacement would bypass the installed version, local changes and the guard for unsupported releases.

On a 10-core arm64 Mac with Node 24.18.0, run `pnpm workspace:test` in a disposable checkout at 589e003 with a frozen install. For the two middle trials, replace only the two workflow process launches in `workspace/project.mjs`. Invoke the matching prebuilt release CLI with the workflow subcommand in place of Node and the workflow script. Preserve arguments, environment, working directory, output pipes, timeouts and the worktree opt-out. The project files still contain the original JS implementation. All 23 tests passed each time, including restart, concurrent worktrees, access, cancellation, stale evidence, journal recovery and acceptance. The fixture simulates the model client.

| Trial | Wall seconds | CPU seconds, user + system |
| --- | ---: | ---: |
| JavaScript 1 | 68.63 | 56.21 |
| Rust 1 | 74.87 | 62.56 |
| Rust 2 | 52.43 | 48.05 |
| JavaScript 2 | 62.89 | 58.32 |

Mean suite elapsed fell from 65.76 to 63.65 seconds (3.2%). CPU fell from 57.27 to 55.31 seconds (3.4%). Within-runner variation exceeded the difference. The small sample cannot predict a production speedup.

For a narrower measure, run 20 consecutive workflow status calls against the same generated solo feature checkpoint with isolation disabled. Repeat in the same order, discarding stdout and checking every exit. JS took 4.02 and 4.22 seconds. The release CLI took 1.01 and 1.02 seconds. This measures repeated command overhead, not the whole service. The Cargo parity test compares checkpoint identity and duplicate-start refusal on generated projects.


## Executable selection

Direct Cargo invocation exercises Cargo's test binary. In the native Harness gate the running release executable can select itself for the CLI fixtures only when its path matches the current checkout's built CLI. A local comparison of 15 status requests took 1.78 and 1.71 seconds in debug builds versus 0.52 and 0.51 seconds with the release build. This avoids switching to a slower binary for process tests that previously used the release launcher. The unit tests, required Cargo evidence, Node reporters and product tests keep their own runners.

## Test ownership inventory

The original Harness-only Cargo target contained 87 tests. Counts include split and combined cases, so the test count alone does not establish parity. The following map covers the 52 original top-level Node suites. The native target owns CLI assertions, including exit codes, failure effects and recovery. Shared fixtures still launch the actual tools when the tool boundary is the contract.

| Cargo module | Cases | Original suites and contracts |
| --- | ---: | --- |
| adaptive | 7 | adaptive-execution, adaptive-runtime. Planner overrides, legacy checkpoints, replay, assignment integrity and usage |
| evidence | 10 | acceptance-proof, artifacts, scenario-cli, qa-recovery, verification-workflow. Shared verification, traceability, manual evidence and retries |
| flows | 19 | task-worktree, roles, agent-negative-evals, design. Git isolation and cleanup, assignment freshness, faulty deliveries, generation and wizard inputs |
| gates | 21 | check-runner, adaptive-verification, upgrade. Gate selection, failure diagnostics, retries, upgrades and inventory |
| harness | 18 | harness. Generation, browser defaults, routing, feedback, workflow status, design gates and report recovery |
| routing | 10 | skills, integrity, rust-cli. Skill selection, handoff examples, CLI inventory, standalone output and QA visibility |
| rust_workspace | 2 | preflight and the paired Workspace checkpoint test. The third acceptance example lives in flows/worktree |

Before the final port the remaining Node files have these runtime responsibilities. Some run the native CLI as one side of a comparison or to generate a real input for JavaScript.

| Boundary | Remaining suites |
| --- | --- |
| JavaScript fallback, fixture bridges, hooks, reporting and state compatibility | acceptance-proof, adaptive-execution, adaptive-runtime, adaptive-verification, artifacts, check-runner, dashboard, feedback-lessons, integrity, qa-recovery, rebase-scope, rust-cli, stage-runtime, task-worktree, test-results, upgrade, verification-plan, verification-workflow, verify-candidate |
| Package consumption, adoption, npm, terminal and installer behavior | adopt-checks, cli, extension-checks, interactive-install, modular-install, npm-adoption |
| JavaScript profile, guide fetch, skill snapshots, UI capture and Workspace service | design, download-design, harness, role-updates, skills, ui-capture, workspace-adaptive |
| JavaScript evaluators, cost reports, retry coordinators, model and cache fixtures | adaptive-evals, codex-executor, cost-report, fixture-cache, gate-failure-diagnostics, mode-evals, mode-evidence, mode-recovery, pilot-workflow, plain-evals, planning-replay, product-outcomes, project-knowledge-index, real-world-baseline, team-stage-cost, verification-stores |

The Workspace suite, generated Vitest checks and Playwright journeys continue to test their actual runtimes. No runtime test is replaced by a source-text check or a wrapper that runs the entire old suite.

The four test gates separate CLI units, Workspace units (30), integration targets (90 harness flows, 73 runtime contracts and 70 project contracts) and generated project checks. Rust owns the assertions. Browser API bridges and downstream fixtures still exercise JavaScript.
