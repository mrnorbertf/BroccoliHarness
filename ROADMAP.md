# BroccoliHarness roadmap

Create standalone projects reliably and verify changes from request to acceptance. The [platform plan](docs/platform.md#next-steps) sets the direction and pilot criteria. Work in another repository requires a separate request from its owner.

[Roadmap rules](.agents/skills/broccoli-roadmap/SKILL.md) · `pnpm roadmap next`

## Now

## Next

- `pilot-workflow` Try the workflow in a pilot. Compare cold starts and resumption with the original process.
- `monitor-opt-in` Open the [optional agent workspace](docs/monitor-workspace.md) for one selected checkout. Prove the default monitor stays read-only and a clean generated project works without the extension.

## Later

- `pilot-reading-list` (after pilot-workflow) Test the [first application scenario](docs/architecture.md#first-application-pilot) including permissions, retries and deletion.
- `shared-libraries` Extract shared libraries once a second consumer and a compatibility test are confirmed.
- `delivery-rehearsal` Measure the standard profile in a temporary environment and test recovery and rollback.
- `monitor-backlog` (after monitor-opt-in) Show unstarted roadmap items alongside active workflows. Explain eligibility and dependencies without modifying files or starting agents.
- `monitor-dispatch` (after monitor-backlog) Launch one real agent from a ready card. Bind it to one workflow and recover the same run after a lost reply or restart without duplicating work.
- `monitor-thread` (after monitor-dispatch) Ask a running agent a question and receive its reply on the card. Preserve the thread across reconnects and show when live delivery is unavailable.
- `monitor-revise` (after monitor-thread) Preview and apply a requirement change during work. Record the new version, revisit the affected stage and reject stale results.
- `monitor-review` (after monitor-revise) Review a verified change, request revisions or accept the current version once. Unlock dependents only after successful delivery.
- `monitor-inbox` (after monitor-review) Answer a blocking question, recover a failed run and open a pending review from one attention list without losing task context.
- `monitor-batch` (after monitor-review) Preview and queue 40 tasks with one writer. Check ordering, pause, cancellation, dependency changes and restart without duplicate runs.
- `monitor-parallel` (after monitor-batch) Run independent tasks in isolated worktrees up to a configured limit. Integrate one at a time and recheck conflicts and stale results.
- `monitor-pilot` (after monitor-inbox, monitor-parallel) Rehearse the [40-task scenario](docs/monitor-workspace.md#acceptance-rehearsal), record a live exchange and verify return to the standalone CLI.

## Ideas

## Done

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
