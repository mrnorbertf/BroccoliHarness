# __PRODUCT__

See [stage cards and Codex execution](docs/workflow-architecture.md) and [npm adoption](docs/npm-adoption.md).

The starter connects React to Axum through `GET /api/health`. Select **Check API** to see **API available**. If the server is unavailable, the button keeps focus for a retry with Enter. This example needs no database, credentials, or external API.

## Local setup

Use Node 24.18+, pnpm 11.25.0, and Rust 1.98.0 with Cargo, rustfmt, and Clippy on PATH. Run from the project root. Install the pinned local Graphify tool with `uv tool install graphifyy==0.8.25` and ensure it is on PATH. See [linked artifacts](docs/artifacts.md).

```sh
pnpm setup
pnpm exec playwright install --only-shell chromium
pnpm check:ci
```

On a clean Linux system, add `--with-deps` to install browser dependencies. For local development, run `pnpm api` and `pnpm dev` in separate terminals. Open the [web client](http://127.0.0.1:5173) or [API schema](http://127.0.0.1:3100/api/openapi.json). Stop your dev processes before `pnpm check:ci` so Playwright can bind ports 3100 and 5173.

## Isolated tasks

Run `pnpm preflight` to check Node, pnpm, Cargo and Rust. On a committed Git branch, `pnpm workflow start` gives implementation tasks a [worktree](docs/harness.md#task-worktrees) by default. Edit there and run workflow commands from the original checkout. Verification tests a temporary copy. Use [verification levels](docs/harness.md#verification-levels) to avoid repeating checks. The lead can run `pnpm workflow quick ID` during edits and `pnpm workflow verify ID "Evidence"` for acceptance. A completed, clean worktree is removed automatically after the workflow confirms a merge. The branch and local report remain available.

## Roadmap

Refine the draft first scenario in [ROADMAP.md](ROADMAP.md) with your agent. Describe what the user should achieve. Run `pnpm roadmap` for current work and history, or `pnpm roadmap next` for the next available goal. Agents use [broccoli-roadmap](.agents/skills/broccoli-roadmap/SKILL.md) by default. See the [dependency example and acceptance rules](docs/harness.md#roadmap).

## Agents in your application

Start with one [product scenario](docs/project-profile.md#product-agents). Read the [agent standard](docs/product-agents.md) and [interaction guide](docs/product-agent-experience.md). Run `pnpm workflow skills design ai,ui` to see the local guidance. The starter includes no agent service or model credentials.

## Agent browser

Agents and CI use headless Chromium by default, with a separate context for each parallel agent. To see a run, ask for a separate browser window or run these commands from the project root with ports 3100 and 5173 free.

```sh
pnpm exec playwright install chromium
pnpm exec playwright test e2e/health.spec.ts --headed
```

A visible window requires the full Chromium build. The [session rules](.agents/CONTEXT.md#agent-browser) allow your personal Chrome only on explicit request for the current task.

## Agent roles

```sh
pnpm workflow roles verify api,web
pnpm workflow start retry-order feature "Retry after a lost response" --scope api,web --roles explorer,contract
pnpm roles:check
pnpm roles:updates
```

The stage determines the [owner and supporting roles](docs/harness.md#role-assignments). Use `--roles` to require specific checks. The CLI also suggests useful roles. The [source registry](.agents/role-sources.yaml) links local roles to their upstream versions. The update check reads GitHub without changing the adaptations.

For small application changes, give the test a title such as `[add-task] Reject blank titles`. The ordinary verification run attaches the result to the task. For a linked change, match each proposal scenario title after the task prefix. See [scenario evidence](docs/harness.md#scenario-evidence).

## Research and verification reports

Use `--scope search,analogs` on a research task to [find sources and compare products](docs/harness.md#research-tools) with Agent Reach and REA. Run `pnpm workflow skills collect search,analogs` to preview the skills.

After verification or completion, open [the Markdown report](docs/harness.md#workflow-reports) at `.work/reports/ID/report.md` for agent results and annotated product screenshots. Run `pnpm workflow report ID` to refresh it.

## Workflow feedback

Run `pnpm feedback report` to count workflow events and affected tasks. Use `pnpm feedback review` to find recurring problems and suggested checks. [Feedback](docs/harness.md#workflow-feedback) stays in the local checkout.

For [local collection](docs/harness.md#collect-from-connected-projects), connect this directory from BroccoliHarness. For [manual transfer](docs/harness.md#transfer-anonymous-feedback), run `pnpm feedback export` here and inspect `.work/feedback-export.json` before sharing. The command never sends the file.

## Task monitor

Use the [design system](.agents/CONTEXT.md#design-system) for all interfaces, including the monitor. Include `ui` in the task scope and record decisions and verification with `--ds` at design and verify.

Run `pnpm dashboard`, then open the [local monitor](http://127.0.0.1:4317). The command builds from [local source](.agents/dashboard/src/). Run `pnpm dashboard:build` to build separately. See [monitor tokens, states, and motion](.agents/dashboard/DESIGN.md).

```sh
pnpm workflow start add-search feature "Search by title" --mode team --scope web,ui
```

For this example, the lead runs `pnpm artifacts init add-search --ui` in the task tree and saves the proposal, design and UX plan at the relevant stages.

In chat, ask the agent to use Team or Solo. Auto is the default. For work started in a terminal, give the agent its task ID. Solo uses one agent. Auto delegates a substantive task by default. Use `--size small` for a focused edit or `--size large` for split work and independent verification. Team uses a separate specialist for each specialist-led stage. The agent client launches subagents. The start command records the task. See [monitor events and limits](docs/harness.md#task-monitor).

## Stack skills

Set [task scopes](.agents/CONTEXT.md#task-scopes) when starting work. For example, `--scope api,web,ui` connects stages to server and client guidance. Inspect recommendations without changing any task.

```sh
pnpm workflow skills verify api,web,ui
pnpm workflow skills design creative,landing
```

Use `creative` for [ideas and names](.agents/skills/broccoli-antialgorithm/SKILL.md), `landing` for [scroll-driven demos](.agents/skills/broccoli-scrolltide/SKILL.md), and `visualize` for [interactive explanations](.agents/skills/broccoli-visualize/SKILL.md). Both visual scopes include `ui` automatically.

`pnpm skills:check` validates adaptations and links locally. `pnpm skills:updates` checks [pinned upstream versions](.agents/skill-sources.yaml) on GitHub. Exit code 2 requests review, and code 1 indicates an incomplete check. Verify upstream changes in BroccoliHarness before moving them with the registry and licenses.

## First change

The web app uses [shadcn/ui over Base UI](DESIGN.md#component-system). Run component commands from `apps/web`.

Before the first screen, record the agreed visual style, logo, icons, and motion in [DESIGN.md](DESIGN.md). Update the guide manually if the YAML selection changes.

Complete the [project profile](docs/project-profile.md). `pnpm plan` validates [broccoli.yaml](broccoli.yaml) and lists target dependencies in order. Additional clients, cloud services, and modules in the plan require implementation. The harness version lives in [.agents/VERSION](.agents/VERSION).

1. Read [AGENTS.md](AGENTS.md). Start with `pnpm workflow start add-first-flow feature "Implement the first scenario from the profile"`.
2. For a significant change, run `pnpm artifacts init add-first-flow` in the task tree. Add `--ui` for interfaces. Write the proposal and technical design, plus the visual plan when applicable. Run `pnpm artifacts:validate` and inspect the links with `pnpm artifacts graph add-first-flow`.
3. After a Utoipa schema change, run `cargo run --locked -- --openapi > openapi.json`, review compatibility, and update the client. The Rust test compares the snapshot with the generated schema.
4. Follow the [stage contracts](.agents/CONTEXT.md). `pnpm check` validates the profile, routes, linked artifacts, Rust, TypeScript, Biome, and Vitest. `pnpm check:ci` adds the web build and Playwright. Add module checks from the [operations guide](docs/operations.md).

The generator leaves Git setup and publication to you. For independent history, use a directory outside other Git repositories.

## Project extensions

Keep product guidance, workflows, skills and checks in `.broccoli/`. Read the knowledge files listed in `.broccoli/config.yaml` when present. Follow the [extension guide](docs/extension-layer.md) to validate changes and preview upgrades. Preserve managed files during adoption.
