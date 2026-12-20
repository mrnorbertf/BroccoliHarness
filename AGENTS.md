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

When a call map, compatibility check, review, or release assessment is required, declare the [additional roles](docs/harness.md#role-assignments) with `--roles` at start. Check assignments with `pnpm workflow status ID`.

The lead opens or continues one [workflow](.agents/CONTEXT.md) per routed task. Follow the requested mode. In **Auto** (default), delegate a substantive assignment early for medium work. Split large work across specialists and reserve an independent check. Keep small changes local. Record constraints when delegation is unavailable. In **Solo**, work alone. In **Team**, launch a separate specialist for each stage owned by a role other than lead. The lead records work and results via `work`, `finish`, and `cancel`. Subagents report to the lead and leave workflow writes and further delegation to the lead.
