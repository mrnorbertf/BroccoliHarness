# BroccoliHarness

BroccoliHarness gives coding agents a project-local workflow. Start with a goal, track changes in Git and review test evidence before delivery. Use it in an existing repository, install individual skills or generate a standalone **React + Rust** app.

[Install](#install-in-one-command) · [Run the starter](#run-the-starter) · [Give an agent a task](#give-an-agent-a-task) · [Watch the work](#watch-the-work) · [Verify a change](#verify-a-change) · [Changelog](CHANGELOG.md)

<picture>
  <source media="(prefers-reduced-motion: no-preference)" srcset="docs/images/generate.svg">
  <img width="920" src="docs/images/generate.png" alt="A garden profile becomes a React web app, an Axum API and project-local workflow tools and tests.">
</picture>

Follow one request from the [React button](templates/product/apps/web/src/main.tsx) to the [Rust handler](templates/product/apps/backend/src/main.rs) and the [retry test](templates/product/e2e/health.spec.ts). Use that path as a working example for your first feature.

## Install in one command

Use Node.js 24.18+, npm and Git on macOS or Linux. Run this command from your project or the parent directory of a new project.

```sh
npx --yes https://github.com/mrnorbertf/BroccoliHarness/releases/download/v0.10.0/broccoli-harness-0.10.0.tgz
```

Choose the project, components and skills with the arrow keys, Space and Enter. Review the destination before confirming. Escape cancels without writing project files.

| Goal | Where to start | What to choose |
| --- | --- | --- |
| Add a workflow to an existing repo | Project root | Keep the engine and select skills. [Preview the changes](docs/installation.md#start-with-an-existing-project) first. |
| Install skills only | Project root | Turn off the engine and [choose individual skills](docs/installation.md#choose-components). |
| Build a new app | Parent directory | Choose a new directory and the React + Rust starter. Check the [prerequisites](#run-the-starter) first. |

The command downloads the [GitHub release](https://github.com/mrnorbertf/BroccoliHarness/releases/tag/v0.10.0). The CLI has not been published to the registry. See [installation and removal](docs/installation.md) for agent settings, updates and recovery.

## Run the starter

Use Node 24.18+, pnpm 11.25.0 and Rust 1.98.0 with Cargo, rustfmt and Clippy on your PATH. Install the pinned Graphify tool with uv for local artifact checks and ensure its executable is on PATH. If the wizard already completed setup, open the generated directory and skip to the two terminals below.

Checkouts and generated starters use the [Rust CLI](docs/harness.md#native-cli) by default. The first CLI command builds the release binary automatically. Run `pnpm native:build` to build ahead of time. Run `pnpm native:test` to exercise the locked Rust workspace.

To create the same starter from a terminal, run these commands in a directory where `garden` does not yet exist.

```sh
uv tool install graphifyy==0.8.25
npx --yes https://github.com/mrnorbertf/BroccoliHarness/releases/download/v0.10.0/broccoli-harness-0.10.0.tgz create garden --no-install
cd garden
pnpm run setup
```

If you just installed rustup and your shell cannot find Cargo, run `. "$HOME/.cargo/env"`. Open two terminals in `garden`. Run `pnpm api` in one and `pnpm dev` in the other.

1. Open the [web app](http://127.0.0.1:5173), then select **Check API**. Look for **API available**.
2. Stop the API and try again. The page explains the failure and keeps the button focused.
3. Restart the API. With focus back in the page, press **Enter** to retry. You can inspect the [OpenAPI schema](http://127.0.0.1:3100/api/openapi.json) while the server runs.

Stop both dev processes before the automated run. Playwright starts its own servers on ports 3100 and 5173.

```sh
pnpm exec playwright install --only-shell chromium
pnpm check:ci
```

The tests cover duplicate submissions, a dropped request, malformed JSON, keyboard recovery and browser isolation. The [generated README](templates/product/README.md) includes setup and headed browser instructions.

<details>
<summary><strong>Choose a design, use a YAML profile or bring an existing project</strong></summary>

For the source checkout examples, clone BroccoliHarness and run `pnpm install --frozen-lockfile` in its root. Then pick one of these paths before creating the project. Each creation command needs an unused destination.

- **Choose a style.** Run `pnpm broccoli init garden --brief "Family task planner" --out ../garden`. Compare three references, select one to download its guide, or press Enter to skip the download. The wizard saves your brief in `DESIGN.md`. For a local guide or custom sources, see [design options](docs/design.md).
- **Preview a profile.** Try the [minimal profile](examples/minimal.yaml), [design choices](examples/design.yaml) or [reading list profile](examples/reading-list.yaml). Inspect implied dependencies before generation.

```sh
pnpm broccoli plan examples/reading-list.yaml
pnpm broccoli create --config examples/reading-list.yaml --out ../reading-list-pilot
```

- **Work in chat.** Ask [`$broccoli-create`](.agents/skills/broccoli-create/SKILL.md) to compare designs for a new product. For an existing repo, use [`$broccoli-adopt`](.agents/skills/broccoli-adopt/SKILL.md) to preserve local rules and review conflicts.

**Generated today** · React, TypeScript, Vite, shadcn/ui over Base UI and Tailwind, plus Axum, Tokio, Utoipa, OpenAPI, linked artifacts, lockfiles and CI. Optional modules, native clients, repository-wide indexing and deployment profiles are [plans](docs/platform.md). Generation leaves Git initialization, external integrations and infrastructure provisioning to you.

</details>

## Give an agent a task

For a solo project, keep notes in any Markdown file. Put a short goal under **Ideas** or **Next** in `ROADMAP.md` when you want it in the backlog. You can edit it without starting an agent or opening the monitor.

In the generated project, fill in `docs/project-profile.md` and run `pnpm roadmap next`. The first goal is a draft. Give the agent a concrete action and a way to tell whether it worked.

> Use the Broccoli adaptive workflow. Replace the draft first scenario with `add-task`. A user can type a title and press Enter to add a task. Reject blank titles. If the response is lost, retrying must leave exactly one row. Show me the test that proves it.

The lead uses the same ID in [the roadmap](docs/harness.md#roadmap), the workflow and the change directory. For this interface, run `pnpm artifacts init add-task --ui` once in the task tree printed by start. The proposal explains the goal, its motivation and the chosen approach. The design describes the technical solution. The UX document defines how the interface looks and behaves. After a break, ask the next agent to resume `add-task`. It can inspect the recorded stage and compare earlier results with the current files.

**Prefer the terminal?** In the project’s `ROADMAP.md`, replace the draft under **Next** with the line below. Preview the plan, then start the task once. Give the resulting ID to your agent. The CLI records the task. Your agent client runs the work.

```md
- `add-task` Add a task from one line of text. Reject blank titles and prevent duplicates on retry.
```

```sh
goal="Add a task from one line of text and prevent duplicates on retry"
node .agents/scripts/plan.mjs "$goal" --id add-task --scope api,web,ui
pnpm workflow start add-task adaptive "$goal" --scope api,web,ui
pnpm workflow status add-task
```

In 0.10.0, start with [adaptive planning](docs/adaptive-planning.md) by default. It recommends a route, size and mode based on scope and risk. A solo developer can use any mode. For an explicit choice, add the same flags to both commands, such as `--mode team --source owner`.

| Route | What the agent does first | Where it ends |
| --- | --- | --- |
| [Feature](.agents/workflows/feature.yaml) | Define observable behavior and failure cases | Verified handoff |
| [Bugfix](.agents/workflows/bugfix.yaml) | Reproduce the defect | Verified fix |
| [Improvement](.agents/workflows/improvement.yaml) | Measure a baseline | Comparison against the baseline |
| [Research](.agents/workflows/research.yaml) | Gather sources and compare options | Findings and an experiment |

For small application changes, give the test a title such as `[add-task] Reject blank titles`. The ordinary verification run attaches the result to the task. For a linked change, match each proposal scenario title after the task prefix. See [scenario evidence](docs/harness.md#scenario-evidence).

## Research and verification reports

See [linked artifacts and Graphify](docs/artifacts.md), [stage cards and Codex execution](docs/workflow-architecture.md) and [npm adoption](docs/npm-adoption.md).

Use `--scope search,analogs` on a research task to [find sources and compare products](docs/harness.md#research-tools) with Agent Reach and REA. Run `pnpm workflow skills collect search,analogs` to preview the skills.

After verification or completion, open [the Markdown report](docs/harness.md#workflow-reports) at `.work/reports/ID/report.md` for agent results and annotated product screenshots. Run `pnpm workflow report ID` to refresh it.

## Learn from repeated problems

In this repository or a new project, run `pnpm feedback report` to see which workflow events recur and how many tasks they affect. Use `pnpm feedback review` for examples and suggested checks. [Feedback](docs/harness.md#workflow-feedback) stays in the local checkout.

From BroccoliHarness, connect each local project once. Then run `pnpm feedback collect` whenever you want to refresh anonymous counts for all connected projects.

```sh
pnpm feedback connect ../garden
pnpm feedback connect ../library
pnpm feedback collect
```

Use `pnpm feedback list` to inspect connections. See [local collection](docs/harness.md#collect-from-connected-projects) for existing slots and [file transfer](docs/harness.md#transfer-anonymous-feedback) for projects on other machines.

## Build an agent into your application

Use the [product agent standard](docs/product-agents.md) to specify what an application agent may read, change and remember. The [interaction guide](docs/product-agent-experience.md) covers conversation, approvals, voice and editable results. Both travel with every generated project. The starter runs without a model or provider credentials.

Run `pnpm workflow skills design ai,ui` to inspect the guidance. Include `ai` in the feature scope and add `mcp` for MCP integration. See the [article-to-task example](docs/product-agents.md#worked-scenario).

## Watch the work

Run `pnpm dashboard` in the project and open the [task monitor](http://127.0.0.1:4317). Select a task to see agent updates under the current stage in **Workflow**. Open **Activity** for the event log. Press `/` to search. In this example the API retry test passed and the web agent is still working on focus recovery.

[![Local task monitor with sample data. Add-task is at implementation, three of six stages complete. A second research task is blocked.](docs/images/task-monitor.png)](docs/images/task-monitor.png)

**Solo** keeps work with the lead except where independent checks are required. **Auto** delegates selected work. **Team** assigns a specialist to each non-lead stage. The [nine roles](docs/harness.md#role-assignments) have [model and effort defaults](docs/agent-models.md).

The stage and scope select relevant instructions. Preview them without starting a task.

```sh
pnpm workflow roles verify api,web
pnpm workflow skills verify api,web,ui
pnpm workflow skills design creative,landing
pnpm workflow skills verify visualize
```

Use `--roles explorer,contract` at start to require a call map and compatibility review. For open-ended writing or layout, use `creative`. For a scroll demo or interactive explanation, use `landing` or `visualize`. Both include `ui`. See the [skill catalog](docs/skills.md) and [scope guide](.agents/CONTEXT.md#task-scopes).

In a follow-up on the same three reduced historical tasks, all 12 submissions passed the matched primary checks. Harness deliveries rose from 4/9 to 8/9, and estimated credits per delivery fell from 20.42 to 10.56. Total estimated workflow credits rose from 81.70 to 84.46. The sample was small, verification timing differed and the trials omitted full product CI. [Cost comparison](docs/cost-comparison.md)

An opt-in replay with Sol for read-only diagnosis and design again passed all 12 primary checks. Compared with the Team precheck cohort, estimated Harness credits per delivery fell from 10.56 to 9.18, and summed trial time rose from 828 to 935 seconds. Seven of nine Harness trials delivered, below the prior 8/9. [Planning model comparison](docs/cost-comparison.md#planning-model-cohort)

## Run an agent from the backlog

From a BroccoliHarness checkout with dependencies installed, start the [optional workspace](docs/monitor-workspace.md) for one trusted project.

```sh
pnpm workspace /absolute/path/to/project
```

Open the private URL printed in your terminal. Select goals, preview the queue and confirm the agent’s access. Use **Read-only inspection** for planning. The local Codex client needs a configured account for agent runs. The [regular monitor](#watch-the-work) remains read-only. Generated applications require no workspace installation.

## Isolated tasks

Run `pnpm preflight` to check Node, pnpm, Cargo and Rust. On a committed Git branch, `pnpm workflow start` gives implementation tasks a [worktree](docs/harness.md#task-worktrees) by default. Edit there and run workflow commands from the original checkout. Verification tests a temporary copy. A completed, clean worktree is removed automatically after the workflow confirms a merge. The branch and local report remain available.

## Verify a change

![Implementation leads to verification. A passing check allows delivery. A failed check sends the task back for a fix and another run.](docs/images/verify.svg)

On the feature route the lead records discovery, requirements and design before implementation. At **verify**, `pnpm workflow verify` selects [checks for the task](docs/harness.md#verification-levels), reuses matching focused results and checks that the candidate stayed unchanged. Full CI remains required before integration. For UI work, `--ds` records design decisions at design and actual keyboard, viewport, motion and recovery checks at verify.

Run `pnpm workflow handoff add-task --qa` and share the output with QA. It lists checks, observations and gaps by scenario. For [targeted recovery](docs/adaptive-runtime.md#qa-evidence-and-targeted-recovery), stop outstanding workers and use the exact scenario title.

- **Missing evidence.** Run `pnpm workflow back add-task verify "Missing retry observation" --missing "Retry after a lost response"` and check the same revision.
- **Confirmed defect.** Run `pnpm workflow back add-task implement "Retry adds a duplicate" --defect "Retry after a lost response"` and fix the code.
- **After either return.** Repeat independent review and required verification assignments, then run `pnpm workflow verify add-task "Evidence" --full` with the actual results.
- **Checks passed.** Review the evidence and finish delivery with `pass`. The linked goal moves to **Done**. Publication is a separate decision.

[Workflow commands and recovery](.agents/CONTEXT.md) · [Design system](.agents/dashboard/DESIGN.md) · [Isolated browser sessions](.agents/CONTEXT.md#agent-browser)

## Work on BroccoliHarness itself

Run these in the **harness root**. Use `pnpm artifacts:validate` to check the linked documents and `pnpm artifacts graph ID` to inspect one change in its checkout.

| Command | What it checks |
| --- | --- |
| `pnpm check` | Graphify artifact validation, generation, profile conflicts, links, roles, workflows, recovery and Workspace tests and build |
| `pnpm check:ci` | All of the above plus a clean temporary project, dependency installation, builds and headless Chromium tests for the app and monitor |
| `pnpm skills:check` and `pnpm roles:check` | Local provenance and pinned upstream snapshots |
| `pnpm skills:updates` and `pnpm roles:updates` | Upstream changes on GitHub, leaving local adaptations untouched |

The first clean run needs network access, free ports and Chromium system dependencies. When extending the [template](templates/product/), update its [file manifest](templates/files.txt), tests and docs. The generator writes `broccoli.yaml`, `.agents/VERSION` and any selected design reference separately.

[Roadmap](ROADMAP.md) · [Architecture](docs/architecture.md) · [Decisions](docs/decisions.md) · [Operations](docs/operations.md) · [Agent workflow](docs/harness.md) · [Adoption checklist](docs/audit.md)

## Project extensions

Keep product guidance, workflows, skills and checks in `.broccoli/`. Read the knowledge files listed in `.broccoli/config.yaml` when present. Follow the [extension guide](docs/extension-layer.md) to validate changes and preview upgrades. Preserve managed files during adoption.
