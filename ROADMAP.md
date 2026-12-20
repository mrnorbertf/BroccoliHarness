# BroccoliHarness roadmap

Create standalone projects reliably and verify changes from request to acceptance. The [platform plan](docs/platform.md#next-steps) sets the direction and pilot criteria. Work in another repository requires a separate request from its owner.

[Roadmap rules](.agents/skills/broccoli-roadmap/SKILL.md) · `pnpm roadmap next`

Keep personal notes and backlog items in plain Markdown. A solo developer can plan without launching a workflow, agent or server. Prioritize evidence of working software over additional coordination features.

## Now

## Next

- `solo-overhead` (after pilot-workflow) P1. Let the lead select a route and execution mode after inspection. Fold routine planning into small Solo changes, drop self-assignments and measure three levels of work without losing acceptance or recovery.
- `adaptive-workflows` (after solo-overhead) P1. Use one plan for chat and Workspace. Select stages, skills and Solo, Auto or Team from the task and project constraints. Honor explicit choices and keep planning read-only.
- `quality-gates` (after adaptive-workflows) P1. Require evidence for the affected behavior, contracts, UI, permissions and review independently of the chosen stages. Reject stale evidence and weaker plans.
- `workflow-replanning` (after quality-gates) P1. Revisit the plan when the diff or risk grows. Preserve the task ID, accepted inputs and valid evidence, invalidate affected checks and recover after interruption.
- `adaptive-evals` (after workflow-replanning) P1. Rerun small, medium and complex tasks with automatic selection, compare Markdown, Solo, Auto and Team, and check quality, recovery and human interventions. Separately test cheaper models on small tasks with identical gates. Count time and cost per accepted result including retries and escalation.
- `pilot-reading-list` (after pilot-workflow) P1. Run the [first application scenario](docs/architecture.md#first-application-pilot) with PostgreSQL, two users, concurrent updates, lost responses, retries, deletion, migration and recovery.
- `architecture-boundaries` (after pilot-reading-list) P1. Fail CI on forbidden imports, dependency cycles, bypassed access checks and incompatible contracts using positive and negative fixtures from the pilot.

## Later

- `agent-lifecycle` (after adaptive-workflows) P2. Derive assignments, outcomes, cancellation and monitor updates from client events, with recovery for missing or duplicate events.
- `context-budget` (after solo-overhead) P2. Load only relevant stage instructions and skills. Measure their effect and monitor overhead against accepted results and resumed work.
- `review-independence` (after acceptance-integrity) P1. Distinguish solo self-checks from independently reviewed changes. Require distinct reviewers when requested and show omitted assignments with reasons.
- `workspace-recovery` P1. Interrupt a parallel integration after patch application and before checkpoint import. Prove recovery without a duplicate patch or lost edits.
- `feedback-regressions` (after agent-negative-evals) P1. Turn a recurring failure into a reproducible case, compare before and after and run a separate control set before adoption.
- `project-upgrades` P2. Inventory installed components, detect drift and rehearse a preview, conflict-preserving upgrade and rollback on two customized project versions.
- `shared-libraries` Extract shared libraries once a second consumer and a compatibility test are confirmed.
- `delivery-rehearsal` Measure the standard profile in a temporary environment and test recovery and rollback.

## Ideas

## Done

- `pilot-workflow` (after verification-performance, agent-negative-evals) P1. Compare the same solo tasks with plain Codex and Broccoli from cold start and after interruption. Record independent acceptance, rework, time, cost, context and recovery failures. Mark unavailable measurements. · pnpm check:ci ✓ 2026-12-20
- `agent-negative-evals` (after scenario-evidence) P0. Replay incomplete work, weakened tests, invented review, lost context and stale evidence against a generated project. Score false acceptance and valid delivery with independent assertions in CI. · pnpm check:ci ✓ 2026-12-20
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
