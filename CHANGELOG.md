# Changelog

## 0.10.0

- Install complete skill instructions and supporting resources with pinned manifests. Stage cards point to the full files and their SHA-256 digests. Optional third-party runtimes still require separate installation.
- Import an owner-provided design bundle during creation or adoption. Explore the starter catalog, compose pages through public design system exports and check component boundaries.
- Review layout, motion, keyboard recovery and unaided journeys with paired visual examples.
- Track failed verification attempts, recovery and retry costs.

## 0.9.5

- Run module checks independently and select affected tests from a Git comparison. Fall back to full CI when coverage is uncertain.
- Merge related managed tasks with one full check of the combined commit using the native workflow series command.
- Check starter markup before browser acceptance. Set `BROCCOLI_UI_WORKERS=1` to capture both widths sequentially with less memory.
- Record keyboard focus after the final action settles and keep viewport order stable.
- Require reviewers to check state and permissions after waits and before applying effects.

## 0.9.4

- Retire integrated task branches and worktrees while keeping recoverable local archives.
- Check temporary disk capacity and fixture availability before installation. Separate path-sensitive Cargo outputs.
- Plan scenario evidence before implementation and record changes to the selected checks.
- Detect unlinked test titles and missing workspace reporters before expensive individual verification runs.

## 0.9.3

- Archive ignored task reports before removing merged worktrees. Keep private files and uncommitted changes in place.
- Accept dotted GitHub installation tokens in upstream comparisons and build the CLI with Rust 1.98.0 before checking sources.
- Document Lingui catalog management, language switching and fallback behavior in generated projects.

## 0.9.2

- Run the locked Rust CLI by default in Harness and generated projects. Install Rust and Cargo before the first local build.
- Move the Workspace server and Harness test suites to Rust. Preserve browser journeys, journal recovery and access checks.
- Report elapsed and CPU time for quality gates. Keep direct upgrades from 0.9.0 with explicit workflow resume.

## 0.9.0

- Launch the terminal installer with no arguments. Choose the workflow engine, React and Rust starter, and recommended or individual skills.
- Preserve local skills and project checks on updates. Review the selected target before writing.
- Require visual and functional evidence for UI acceptance. Generate React projects with local shadcn/ui components.

## 0.8.0

- Replace OpenSpec with a proposal, technical design and optional UI plan under `changes/ID/`. Preserve previous records under `history/openspec/`.
- Require local Graphify for document acceptance and evidence graphs. Follow the [migration guide](docs/artifacts.md) before updating the runner.

## 0.7.0

- Store project workflows, roles, skills, policies and checks in `.broccoli/`. Inspect effective stages before dispatch.
- Preview and apply managed upgrades from 0.6.0 with conflict detection. See the [extension guide](docs/extension-layer.md).

## 0.6.0 - 2026-12-27

- Reconstruct stage context from accepted cards. Dispatch fresh Codex workers with explicit budgets, optional planning alternatives and demo pauses.
- Keep existing checkpoints, mandatory gates and manual workflows. Add npm project checks to the shared runner.
- Read [execution and recovery](docs/workflow-architecture.md) before upgrading. Finish active work or preserve it on its original runner.

## 0.5.0 - 2026-12-22

### What changed

- **Adaptive planning.** Chat and Workspace use a shared planner to recommend a route, execution mode, roles and verification from the task scope. The workflow records overrides and can replan when risk changes. Eligible small Solo tasks start at implementation. Concurrent workflows share specialist capacity. [Planning guide](docs/adaptive-planning.md)
- **Acceptance and recovery.** Workflows tie QA evidence to the current attempt and candidate revision. A targeted return sends a failure back to the responsible stage and requires fresh affected checks and independent review. Full isolated CI remains required for integration and release. [QA evidence and recovery](docs/adaptive-runtime.md#qa-evidence-and-targeted-recovery)
- **Cost comparison.** Across three reduced historical fixtures, all 12 submissions passed the matched primary tests and four of nine Harness trials completed workflow delivery. The report includes failed attempts and recoveries. Credits are estimates from reported token usage. The small sample and reduced checks limit conclusions about cost, timing and full product CI. [Cost per accepted result](docs/cost-comparison.md)

### Upgrading

Finish or stop active runs before switching to 0.5.0. Keep the private journal and worktrees. For an existing project, compare the 0.4.2 and 0.5.0 generated references with the local installation. Transfer the workflow modules together, preserve local gates and approval rules, and run full product CI before integrating. [Adoption guide](.agents/skills/broccoli-adopt/SKILL.md)

To roll back, pause dispatch and stop workers. Preserve edits and both versions' checkpoint history. Restart the previous checkout with its matching checkpoint state and reverify pending candidates before acceptance.

## 0.4.2 - 2026-12-20

### What changed

- **Workspace discussion.** A question could make a coding agent stop after its reply. Workspace now asks the active agent to answer in a progress update and continue the approved task to verification. Read-only inspection stays read-only.
- **Verification.** The harness and new projects select checks from the files changed by a task. An unchanged low-risk candidate can reuse a successful isolated check. Sensitive or uncertain changes and releases require full CI. The monitor shows the verification level, elapsed time and reused results.

### Upgrading

Finish or stop active runs before restarting Workspace from 0.4.2. Keep the existing journal and worktrees. No data migration is required.

For existing projects, follow the [adoption guide](.agents/skills/broccoli-adopt/SKILL.md) to update the runner, scripts and monitor together. See [verification levels](docs/harness.md#verification-levels) for quick feedback and focused checks. Use `pnpm workflow verify ID "Evidence" --full` for integration and release.

To roll back, pause dispatch, stop active workers, preserve edits and checkpoints, and restart the previous 0.4.1 checkout. Recheck any pending candidate before acceptance.

## 0.4.1 - 2026-12-20

### What changed

- **Optional agent workspace.** Run `pnpm workspace /absolute/path/to/project` from BroccoliHarness. Preview a queue, start local Codex sessions, discuss work in a task, revise the brief and review verified changes. The [workspace guide](docs/monitor-workspace.md) covers access, parallel workers and recovery. The standard dashboard stays read-only.
- **Workflow isolation.** Start implementation tasks in dedicated Git worktrees. Toolchain preflight checks the environment before verification. The runner verifies a separate candidate and preserves unfinished work.
- **Task monitor.** Inspect stage participants, observed models and launch evidence. The monitor distinguishes planned assignments from recorded work.
- **Local feedback.** Record the cause of a problem and a proposed improvement. Shared feedback exports remain limited to aggregate counts.

### Upgrading

New projects receive the updated workflow and monitor. Existing projects can follow the [adoption guide](.agents/skills/broccoli-adopt/SKILL.md) to compare changes. Keep workflow commands and the roadmap in the initiating checkout. Edit and test in the printed task worktree. Projects with an existing isolation process can start a workflow with `--worktree off`.

Workspace is optional and requires a configured local Codex client for agent runs. Keep its private session URL and local history on your machine. Before returning to 0.4.0, pause dispatch, stop active workers and preserve outstanding edits and checkpoints.

## 0.4.0 - 2026-12-20

BroccoliHarness 0.4.0 brings research, visual verification and workflow feedback to the harness and newly generated projects.

### What changed

- **Task monitor.** Follow current assignments in Workflow, inspect history in Activity and press `/` to find a task. The read-only monitor supports light and dark themes and keyboard navigation.
- **Product research.** Use `--scope search,analogs` to select the Agent Reach and REA skills together. The upstream tools are optional and require separate installation.
- **Verification reports.** Verification attempts and completed workflows write local Markdown reports with agent outcomes. The starter records keyboard focus, a pending request, a simulated outage and recovery at 390 and 1440 pixels.
- **Feedback.** Review recurring problems locally with `pnpm feedback review`. Connect selected projects with `pnpm feedback connect PATH` and refresh aggregate counts with `pnpm feedback collect`. Manual export and import are available across machines.
- **Development dependencies.** The harness and starter pin `tar` 8.1.10 for the `skills` dependency of OpenSpec 2.4.1.

### Upgrading

New projects receive the updated workflow and monitor automatically. Existing projects keep their files. Use the [adoption guide](.agents/skills/broccoli-adopt/SKILL.md) to review and apply updates selectively. Keep the local `.work/` folder private and review reports before sharing.

The optional workspace for dispatching tasks and messaging agents is documented in the [architecture proposal](docs/monitor-workspace.md). The shipped monitor remains read-only.
