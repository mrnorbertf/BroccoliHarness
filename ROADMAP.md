# BroccoliHarness roadmap

Create standalone projects reliably and verify changes from request to acceptance. The [platform plan](docs/platform.md#next-steps) sets the direction and pilot criteria. Work in another repository requires a separate request from its owner.

[Roadmap rules](.agents/skills/broccoli-roadmap/SKILL.md) · `pnpm roadmap next`

Keep personal notes and backlog items in plain Markdown. A solo developer can plan without launching a workflow, agent or server. Prioritize evidence of working software over additional coordination features.

## Now

## Next

- `repeat-product-outcomes` (after product-outcomes) P1. Balance repetitions across modes and cover more task sizes. Measure accepted outcomes, defects, false rejections and developer interventions alongside cost, elapsed time and effort.
- `knowledge-ablation` (after repeat-product-outcomes) P1. Compare plain Codex, project knowledge alone through skills, guides and references, project knowledge plus workflow stages, and the full Harness under the same independent acceptance criteria.
- `longitudinal-outcomes` (after repeat-product-outcomes, knowledge-ablation) P1. Run 10–20 related changes in each isolated comparison arm. Measure how earlier work affects later changes, regressions and the cost of follow-up work.
- `pilot-reading-list` (after pilot-workflow) P1. Run the [first application scenario](docs/architecture.md#first-application-pilot) with PostgreSQL, two users, concurrent updates, lost responses, retries, deletion, migration and recovery.
- `architecture-boundaries` (after pilot-reading-list) P1. Fail CI on forbidden imports, dependency cycles, bypassed access checks and incompatible contracts using positive and negative fixtures from the pilot.

## Later

- `runtime-read-cache` (after execution-cost) P2. If profiling finds repeated filesystem JSON parsing, trial a bounded cache for immutable snapshots keyed by workspace and authoritative revision. Check access per read and test invalidation with writes, deletions, external writers and simultaneous readers. [Cache experiments](docs/cache-options.md)
- `workspace-recovery` P1. Interrupt a parallel integration after patch application and before checkpoint import. Prove recovery without a duplicate patch or lost edits.
- `feedback-regressions` (after agent-negative-evals) P1. Turn a recurring failure into a reproducible case, compare before and after and run a separate control set before adoption.
- `project-upgrades` P2. Inventory installed components, detect drift and rehearse a preview, conflict-preserving upgrade and rollback on two customized project versions.
- `shared-libraries` Extract shared libraries once a second consumer and a compatibility test are confirmed.
- `delivery-rehearsal` Measure the standard profile in a temporary environment and test recovery and rollback.

## Ideas

## Done

- `release-0-9-3` Restore upstream comparisons and publish verified 0.9.3 archives with worktree cleanup and localization guidance. · pnpm check:ci ✓ 2026-12-29
- `merged-cleanup` Archive task evidence after integration, retain useful work from eight completed trees and remove the recovered checkouts. · pnpm check:ci ✓ 2026-12-29
- `rust-workspace` P1. Port the Workspace backend and all remaining Harness and Workspace tests to Rust, preserve access and recovery contracts and compare full CI. · pnpm check:ci ✓ 2026-12-28
- `quality-gate-performance` P0. Profile quality gates, set elapsed time and CPU budgets and detect regressions without dropping coverage. · pnpm check:ci ✓ 2026-12-28
- `rust-first-standard` P0. Enforce Rust for backend, CLI, tooling and quality gates in the standard and generator. Document exceptions and assess adoption in existing projects. · pnpm check:ci ✓ 2026-12-28
- `rust-test-runtime` P0. Migrate Harness tests to in-process Rust, retain process-level CLI coverage and enforce native tests in CI. Compare runtime and process counts. · pnpm check:ci ✓ 2026-12-28
- `rust-default` Build the Rust CLI automatically on first use and after source changes. Keep explicit JavaScript rollback. · pnpm check:ci ✓ 2026-12-28
- `rust-cli` Migrate the entire BroccoliHarness CLI to Rust with equivalent command behavior, workflow state and generated project compatibility. · pnpm check:ci ✓ 2026-12-28
- `legacy-acceptance` Migrate historical workflow acceptance with debt monitor and resume. · pnpm check:ci ✓ 2026-12-28
- `interactive-install` Launch component and skill selection interactively and publish the verified CLI. · pnpm check:ci ✓ 2026-12-27
- `shadcn-default` Default generated React interfaces to shadcn/ui with guidance for AI agents. · pnpm check:ci ✓ 2026-12-27
- `modular-install` Choose workflow engine, reference starter and recommended skills independently across installation and updates. · pnpm check:ci ✓ 2026-12-27
- `one-command` Install and manage Broccoli with a packed CLI in existing and new projects without losing local work. · pnpm check:ci ✓ 2026-12-27
- `design-routing` Route six additional design skills and Visualize through generated UI workflows with verified application. · pnpm check:ci ✓ 2026-12-27
- `acceptance-proof` Require verified application outcomes, reviewed UI journeys and consistent status per task on a shared candidate. · pnpm check:ci ✓ 2026-12-27
- `linked-artifacts` Replace OpenSpec with proposal, design and UX documents linked and verified by Graphify. · pnpm check:ci ✓ 2026-12-27
- `extension-layer` Ship 0.7.0 project extensions and repeatable upgrades preserving mandatory checks and local edits. · pnpm check:ci ✓ 2026-12-27
- `monitor-command` Show one portable start command in generated and adopted project monitors. · pnpm check:ci ✓ 2026-12-27
- `role-sandbox` Enforce read-only specialist declarations on stage launches and validate authority boundaries. · pnpm check:ci ✓ 2026-12-27
- `runner-compat` Accept supported Workspace versions and label npm proof correctly on adopted projects. · pnpm check:ci ✓ 2026-12-27
- `stage-runtime` Ship artifact-driven Codex stage execution, routing and documentation for generated projects. · pnpm check:ci ✓ 2026-12-27
- `workflow-architecture` Document stage cards, context reconstruction and Codex session ownership in a reviewable [design](docs/workflow-architecture.md). · focused checks ✓ 2026-12-27
- `product-outcomes` P0. Implement a measurement method and run the first full-project historical pilot in personalOS and FilmSpec with plain Codex, Solo, Auto and Team. Use independent held-out acceptance checks, blinded quality assessment and product CI. Report accepted outcomes, cost and elapsed time per accepted result including failed attempts and retries, developer effort and explicit measurement unknowns. Keep reduced fixtures for fast regression checks. [Measurement method and pilot](docs/product-outcomes.md) · pnpm check:ci ✓ 2026-12-22
- `diagnosis-design-cost` (after team-stage-cost) P0. Reduce repeated diagnosis and design work while preserving required specialist ownership and independent gates. Repeat the same three historical fixes with plain Codex, Solo, Auto and Team and compare actual planning and delivery costs, elapsed time and independently accepted outcomes. The profile remains opt-in after 7/9 deliveries fell below the 8/9 floor. [Measured results](docs/cost-comparison.md#planning-model-cohort) · pnpm check:ci ✓ 2026-12-22
- `team-stage-cost` (after gate-failure-diagnostics) P0. Measure selective reductions in Team stage overhead while preserving stage ownership and independent acceptance gates. Repeat the matched comparison of plain Codex, Solo, Auto and Team on the same three historical fixes with the same models and acceptance criteria. Compare assignments, time, observed cost and independently accepted outcomes, including failures and retries. [Cost comparison](docs/cost-comparison.md#team-precheck-cohort) · pnpm check:ci ✓ 2026-12-22
- `gate-failure-diagnostics` P0. Give reviewers and contract checkers a way to record actionable, privacy-safe rejection reasons. Prove that bounded recovery can reuse valid evidence on the same candidate revision and that independent review and contract gates still reject unresolved failures. [Evaluation plan](docs/adaptive-evals.md) · pnpm check:ci ✓ 2026-12-22
- `release-0-5-0` (after accepted-result-cost) Update the README and publish BroccoliHarness 0.5.0 on GitHub with a verified source release. [GitHub release](https://github.com/mrnorbertf/BroccoliHarness/releases/tag/v0.5.0) · pnpm check:ci ✓ 2026-12-22
- `accepted-result-cost` (after qa-evidence-recovery) P1. Compare BroccoliHarness with plain Codex on the same three tasks across Solo, Auto and Team under identical independent acceptance criteria. Measure observed tokens and cost per accepted result, include failed attempts and retries, and record measurement limits. [Cost comparison](docs/cost-comparison.md) · pnpm check:ci ✓ 2026-12-22
- `qa-evidence-recovery` (after qa-failure-diagnostics) P0. **Criterion evidence and QA handoff.** Give QA the current candidate, each acceptance criterion, its check and result, and the evidence location. **Selective failed-stage repair.** Return failures to the responsible stage, retain evidence that still applies, and require fresh affected checks and acceptance gates before delivery. Prove both in one verification flow. · pnpm check:ci ✓ 2026-12-22
- `project-knowledge-index` (after execution-cost) P1. Compare scoped reference discovery with a revision-aware project index and check that changed guides and access rules refresh results. Revisit planner caching only if repeated planning shows a material cost. [Cache experiments](docs/cache-options.md#adaptive-planner-repeats) · pnpm check:ci ✓ 2026-12-22
- `dependency-build-stores` (after execution-cost) P1. Measure restored dependency downloads and build stores independently on cold and warm workers. Validate toolchain and lockfile invalidation, parallel isolation and output parity before adoption. [Cache experiments](docs/cache-options.md) · pnpm check:ci ✓ 2026-12-22
- `qa-failure-diagnostics` (after execution-cost) P1. If replayed failures lack actionable reasons, capture the failed check and cause when available and verify that retries address the reported failure. [Evaluation plan](docs/adaptive-evals.md) · pnpm check:ci ✓ 2026-12-22
- `execution-cost` (after adaptive-delivery) P0. Reuse stable agent instructions and scoped context across handoffs and try lower-cost delegation while preserving stage ownership, independent review and acceptance gates. Speed up repeated full CI with isolated artifacts and run separate opt-in trials for Cargo target reuse in the Rust product and immutable synthetic fixture caching in the TypeScript product. Repeat the same three tasks in Solo, Auto and Team and compare time, actual observed cost and independently accepted outcomes, including failed attempts and retries. [Cache experiments](docs/cache-options.md) · [Evaluation plan](docs/adaptive-evals.md) · pnpm check:ci ✓ 2026-12-21
- `adaptive-delivery` (after adaptive-execution) P1. Use `agent-capacity` to share specialist slots across parallel tasks and verify how work queues and resumes when all slots are occupied. Use `knowledge-feedback` to promote confirmed lessons into the applicable skills, guides and references and verify that subsequent tasks can find them. Use `mode-evals` to run the same live tasks in Solo, Auto and Team and compare accepted outcomes, time and observed costs. [Adaptive evaluation plan](docs/adaptive-evals.md). · pnpm check:ci ✓ 2026-12-21
- `adaptive-execution` P0. Prove planner-authority by showing an independent recommendation before applying overrides and recording the reasons for them. Preserve change-attribution through rebase by distinguishing upstream changes from the task's own changes and requiring full integration CI. Capture execution-telemetry for elapsed time, wait time, models, tokens and observed costs. Use ci-incremental to speed up retries while preserving the full integration gate. [Repeat measurements on real tasks](docs/adaptive-evals.md#real-task-replay) and compare the results. · pnpm check:ci ✓ 2026-12-21
- `adaptive-workflows` (after solo-overhead, real-world-baseline, acceptance-integrity) P1. Ship one read-only planner for chat and Workspace that honors explicit choices. Use context-budget, skill-selection, project-guides, reference-selection and project-learning to limit context. Test agent-selection, model-routing, workflow-replanning and parallel-awareness as risk changes. Preserve identity and valid evidence through agent-lifecycle events, stage-transitions, context-handoff and execution-recovery. Enforce quality-gates and review-independence across modes, rejecting stale checks during verification-reuse, verification-scheduling and integration-awareness checks. Run adaptive-evals on small, medium and complex tasks comparing plain, knowledge-only, current and adaptive workflows across Solo, Auto and Team. Include recovery, interventions, quality, time and model costs per accepted result with retries and escalation. Test cheaper models under identical gates. · pnpm check:ci ✓ 2026-12-20
- `real-world-baseline` (after solo-overhead) P0. Report anonymized execution-metrics and quality-baseline from two real projects. Measure time, cost, context, retries, rework and independently accepted outcomes. Identify missing data. · pnpm check:ci ✓ 2026-12-20
- `solo-overhead` (after pilot-workflow) P1. Let the lead select a route and execution mode after inspection. Fold routine planning into small Solo changes, drop self-assignments and measure three levels of work without losing acceptance or recovery. · pnpm check:ci ✓ 2026-12-20
- `pilot-workflow` (after verification-performance, agent-negative-evals) P1. Compare the same solo tasks with plain Codex and Broccoli from cold start and after interruption. Record independent acceptance, rework, time, cost, context and recovery failures. Mark unavailable measurements. · pnpm check:ci ✓ 2026-12-20
- `agent-negative-evals` (after scenario-evidence) P0. Replay incomplete work, weakened tests, invented review, lost context and stale evidence against a generated project. Score false acceptance and valid delivery with independent assertions in CI. · pnpm check:ci ✓ 2026-12-20
- `workspace-pipeline` Follow active Workspace tasks from launch through acceptance. Keep waiting work visible, explain failed checks and show the next safe action on desktop and mobile. · pnpm check:ci ✓ 2026-12-20
- `scenario-evidence` (after acceptance-integrity) P0. Link each required behavior to a runnable check and its result on the candidate. Reject missing, stale or unrelated evidence and report any explicit manual exceptions. Keep notes and documentation lightweight. · pnpm check:ci ✓ 2026-12-20
- `acceptance-integrity` P0. Block documentation-only delivery of a declared application change and stop dependent work from starting without its accepted prerequisite in the base. Prove both failures and positive controls in automated tests. · pnpm check:ci ✓ 2026-12-20
- `release-0-4-2` Publish [BroccoliHarness 0.4.2](CHANGELOG.md) on GitHub with the Workspace discussion fix, risk-based verification from `225b93f`, a source archive, CycloneDX inventory and checksums. · pnpm check:ci ✓ 2026-12-20
- `verification-performance` Reduce repeated checks in the harness and new projects. Measure stages, select checks by risk and reuse successful work while keeping full CI before integration. · pnpm check:ci ✓ 2026-12-20
- `release-0-4-1` Publish [BroccoliHarness 0.4.1](CHANGELOG.md) with the optional workspace, updated workflow tooling, verified source archive and dependency inventory. · pnpm check:ci ✓ 2026-12-20
- `continue-after-discussion` Keep the active Workspace task running after a question. Preserve the original brief and read-only access during inspection. · pnpm check:ci ✓ 2026-12-20
- `monitor-opt-in` Deliver the [optional agent workspace](docs/monitor-workspace.md#acceptance-rehearsal) from backlog launch through live discussion, revision, verified acceptance and isolated queues. Rehearse 40 goals, test a live project and keep generated projects independent. · pnpm check:ci ✓ 2026-12-20
- `workflow-reliability` Isolate tasks and verification in Git worktrees, remove clean merged task trees, check the toolchain early and capture actionable agent feedback in the harness and generated projects. · pnpm check:ci ✓ 2026-12-20
- `monitor-execution` Show stage participants, context, observed models and launch evidence in the [monitor](docs/harness.md#task-monitor). Guide Auto toward delegation for medium and large tasks. · pnpm check:ci ✓ 2026-12-20
- `release-0-4-0` Verify and package [BroccoliHarness 0.4.0](CHANGELOG.md) for publication with a clean generated project. · pnpm check:ci ✓ 2026-12-20
- `monitor-plan` Document the [optional monitor architecture](docs/monitor-workspace.md) for backlog dispatch and live discussion with testable milestones and unchanged project defaults. · pnpm check:ci ✓ 2026-12-20
- `monitor-workflow-view` Show each agent update once under the current stage, keep history in Activity and verify keyboard navigation in the generated monitor. · pnpm check:ci ✓ 2026-12-20
- `feedback-collect` Collect anonymous feedback from all connected local projects with one harness command and preserve good snapshots on individual failures. · pnpm check:ci ✓ 2026-12-20
- `harness-design` Show the active stage, two agents and the first event at 1280 × 800 in a compact neutral monitor with accessible dark and light themes. · pnpm check:ci ✓ 2026-12-20
- `feedback-transfer` Export anonymous feedback totals from generated projects and review imported totals in the harness without double counting. · pnpm check:ci ✓ 2026-12-20
- `research-and-reports` Select REA and Agent Reach for research and review agent outcomes with annotated product screenshots in the harness and generated projects. · pnpm check:ci ✓ 2026-12-20
- `harness-feedback` Collect local workflow feedback and provide report and review commands in the harness and generated projects. · pnpm check:ci ✓ 2026-12-20
- `anonymize-examples` Use synthetic examples throughout the harness and verify a clean generated project. · pnpm check:ci ✓ 2026-12-20
- `product-agent-guidance` Ship the [product agent standard](docs/product-agents.md) and verify AI guidance with and without MCP in a generated project. · pnpm check:ci ✓ 2026-12-20
- `visual-readme` Explain setup, workflow and checks with accessible diagrams and animation in [README](README.md). · pnpm check:ci ✓ 2026-12-20
- `agent-models` Set [models and reasoning levels](docs/agent-models.md) for nine roles, document the calculation and check generation. · pnpm check:ci ✓ 2026-12-20
- `integrate-creative-skills` Integrate three [creative skills](docs/skills.md#documentation-landing-pages-and-dashboards) and check scope selection and project generation. · pnpm check:ci ✓ 2026-12-20
- `stabilize-harness` Resolve 0.3.0 audit findings and recheck the standard and product. · pnpm check:ci ✓ 2026-12-20
- `broccoli-roadmap` Maintain the roadmap by default here and in every new project. Check clean generation, handoff and reopening. · pnpm check:ci ✓ 2026-12-20
- `integrate-agent-roles` Nine roles, source checks and stage assignments. [Guide](docs/harness.md#role-assignments)
- `integrate-stack-skills` Twelve adapted skills with provenance checks. [Catalog](docs/skills.md)
- `isolate-agent-browser` Run checks in isolated Chromium. [Rules](.agents/CONTEXT.md#agent-browser)
- `suggest-design` Select and adapt a guide to a scenario. [Examples](docs/design.md)
