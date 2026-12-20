# BroccoliHarness

Work on the standard and generator. Edit product repositories only when explicitly asked. Write documentation in English.

- For new products use [broccoli-create](.agents/skills/broccoli-create/SKILL.md). For existing projects use [broccoli-adopt](.agents/skills/broccoli-adopt/SKILL.md).
- For harness changes, read [.agents/CONTEXT.md](.agents/CONTEXT.md) and the current stage. Preserve generated-project compatibility. When extending the template, update `templates/files.txt`, checks, and docs.
- See the working features and platform plans in [Architecture](docs/architecture.md). External skills and graph hooks require explicit installation.
- Install once with `pnpm install --frozen-lockfile`. Use [targeted checks](docs/harness.md#verification-levels) during development. The lead runs `pnpm workflow verify ID "Evidence"` once. Require full CI before integration or release. Avoid separate check and CI runs before verification. See [README](README.md) for prerequisites.

## Roadmap

Read [ROADMAP.md](ROADMAP.md) at session start. The lead uses [broccoli-roadmap](.agents/skills/broccoli-roadmap/SKILL.md) when planning, resuming, and handing off. Use a shared ID for each significant goal and its workflow. Confirm priority changes with the owner.

Keep workflow commands and the roadmap in the initiating checkout. Edit and test in the [task worktree](docs/harness.md#task-worktrees) printed by the workflow. After an authorized external merge run `pnpm workflow cleanup ID`. Leave unfinished or dirty trees intact.

## Agent browser

Use a separate headless Chromium via Playwright by default. Give each agent a clean context. For a live demonstration, open a separate Chromium window. Use the user's Chrome only on explicit request for the current task. If Chromium fails, keep the user's browser untouched. See [session selection and test sign-in](.agents/CONTEXT.md#agent-browser).

## Interfaces

For every UI task, including internal tools, templates, and the monitor, apply the [project design system](.agents/CONTEXT.md#design-system) and check accessibility. Include `ui` in `--scope`. Give the implementer the guide and tokens, then record design choices and results with `--ds`.

## Delegation

Inspect the request and code first. The lead chooses the [workflow and mode](.agents/CONTEXT.md#mode-and-agents) and respects explicit choices. A solo developer can use any mode.

- **Solo** for local work. Keep planning for changes to access rules or concurrent writes, even in one file. For a small, understood change use `--mode solo --size small`. Start at implementation when eligible. Use `pass`, `verify`, then the delivery `pass`. Skip self-assignments. Only explicitly required roles need assignment records.
- **Auto** for work that benefits from selective delegation. Delegate a substantive question early on medium tasks. Split large tasks across specialists and reserve an independent check. Record constraints if delegation is unavailable.
- **Team** for coordinated work with separate stage owners. Launch a separate specialist for each stage owned by a role other than lead.

Only the lead writes workflow state. Use `work`, `finish` and `cancel` for actual assignments. Subagents report to the lead without further delegation.
