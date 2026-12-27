# BroccoliHarness

For [stage execution](docs/workflow-architecture.md), the lead may use `node .agents/scripts/workflow.mjs run ID "Goal"` with the selected scope when model execution is authorized. Inside an assigned stage, follow the card, preserve project rules and return evidence. Never start a nested workflow or advance the lead's checkpoint.

Work on the standard and generator. Edit product repositories only when explicitly asked. Write documentation in English.

- For new products use [broccoli-create](.agents/skills/broccoli-create/SKILL.md). For existing projects use [broccoli-adopt](.agents/skills/broccoli-adopt/SKILL.md).
- For harness changes, read [.agents/CONTEXT.md](.agents/CONTEXT.md) and the current stage. Preserve generated-project compatibility. When extending the template, update `templates/files.txt`, checks, and docs.
- See the working features and platform plans in [Architecture](docs/architecture.md). External skills and graph hooks require explicit installation.
- Install once with `pnpm install --frozen-lockfile`. Use [targeted checks](docs/harness.md#verification-levels) during development. The lead runs `pnpm workflow verify ID "Evidence"` once. Require full CI before integration or release. Avoid separate check and CI runs before verification. See [README](README.md) for prerequisites.

## Linked artifacts

Read the [artifact guide](docs/artifacts.md). For material changes the lead maintains `changes/ID/proposal.md` and `design.md`. Include `ux.md` for interface work. Use the same ID as the workflow. Validate the links with local Graphify. Keep evidence in the workflow report and tests.

## Roadmap

Read [ROADMAP.md](ROADMAP.md) at session start. The lead uses [broccoli-roadmap](.agents/skills/broccoli-roadmap/SKILL.md) when planning, resuming, and handing off. Use a shared ID for each significant goal and its workflow. Confirm priority changes with the owner.

Keep workflow commands and the roadmap in the initiating checkout. Edit and test in the [task worktree](docs/harness.md#task-worktrees) printed by the workflow. After an authorized external merge run `pnpm workflow cleanup ID`. Leave unfinished or dirty trees intact.

## Agent browser

Use a separate headless Chromium via Playwright by default. Give each agent a clean context. For a live demonstration, open a separate Chromium window. Use the user's Chrome only on explicit request for the current task. If Chromium fails, keep the user's browser untouched. See [session selection and test sign-in](.agents/CONTEXT.md#agent-browser).

## Interfaces

For every UI task, including internal tools, templates, and the monitor, apply the [project design system](.agents/CONTEXT.md#design-system) and check accessibility. Include `ui` in `--scope`. Give the implementer the guide and tokens, then record design choices and results with `--ds`. Read all routed UI skills in full. Follow the design system JSON contract for `--ds`. Inspect the current narrow and wide screenshots and exercise the changed flow through its actual outcome and recovery. Block on defects or missing evidence.

## Delegation

Inspect the request and code first. The lead previews the [project plan](docs/adaptive-planning.md) with `node .agents/scripts/plan.mjs "Goal"`, honors explicit choices and starts `pnpm workflow start ID adaptive "Goal"` with the same file hints and constraints. Let the planner choose mode, size and route by default. For owner choices add `--source owner`. For an agent override add `--source agent --reason "Why this task needs a different plan"` with concrete evidence. A solo developer can use any [mode](.agents/CONTEXT.md#mode-and-agents).

Follow mandatory local instructions and existing approval limits. Read the current contract and relevant excerpts. Reuse confirmed criteria. Check scoped lessons against current evidence. Keep journal notes private and [promote reviewed guidance](docs/adaptive-planning.md#share-a-confirmed-lesson) only when reusable. On transfer use `pnpm workflow handoff ID`. To reuse [scoped guidance](docs/adaptive-runtime.md#reuse-task-context), add `--context` on first read and `--context KEY` when retaining the matching content. Share only the assigned scope, constraints and required evidence.

- **Solo** for local work. Keep planning for changes to access rules or concurrent writes, even in one file. Start at implementation when eligible. Use `pass`, `verify`, then the delivery `pass`. Skip self-assignments. Only required roles need assignment records. Preserve independent review when required.
- **Auto** for work that benefits from selective delegation. Delegate a substantive question early on medium tasks. Split large tasks across specialists and reserve an independent check. Record constraints if delegation is unavailable.
- **Team** for coordinated work with separate stage owners. Launch a separate specialist for each stage owned by a role other than lead.

Only the lead writes workflow state. Use `work`, `finish` and `cancel` for actual assignments. Subagents report to the lead without further delegation.
