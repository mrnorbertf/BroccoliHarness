# Linked change documents

Keep one set of decisions per change under `changes/ID/`. The roadmap entry, task, directory and test prefix share the same ID. Decisions stay at these paths after delivery. Use Git history to review earlier versions. A new task can link to an earlier decision.

| File | Question | Owner and acceptance |
| --- | --- | --- |
| `proposal.md` | What should change, why now, and why this approach? | The analyst drafts intent, user stories and observable scenarios. The lead accepts the proposal at requirements on a feature. |
| `design.md` | How will the system implement the proposal? | The architect covers interfaces, dependencies, order, failure modes, tests and recovery. Link to the proposal. |
| `ux.md` | What should the user see and do? | For interface work, describe hierarchy, states, interaction, accessibility, responsive behavior and tokens. Link to both other files. |

Keep implementation progress and observations in workflow history. The lead saves approved decisions in the task tree. Read-only participants return drafts to the lead. A discovery worker with write permission can prepare the initial documents. Review changes before accepting a stage. The workflow never turns a draft into approval on its own.

## Start a change

Install the local tool once. CI uses the same version. No model credentials, Git hooks or semantic extraction are required.

```sh
uv tool install graphifyy==0.8.25
pnpm artifacts init home --ui
```

The adapter checks for Graphify 0.8.25. The runner uses Python from the installed Graphify environment. For a separate installation set `GRAPHIFY_PYTHON` to the absolute path of its Python executable. Keep it outside untrusted project directories. The runner imports the library in isolated mode.

Omit `--ui` for work without an interface. Fill the placeholders. Preserve the three proposal headings. Add stories, constraints or examples directly in the proposal. A testable scenario uses an exact heading and a unique title.

```md
## Goal

As a returning editor I can continue my last project from the home page.

## Why

Editors currently have to find the project again after every restart.

## Approach

Read the last successful local selection. This avoids a network request on startup.

### Scenario: Resume with keyboard

Tab to Resume, press Enter and check that the previously selected project opens.

### Scenario: Removed project

Remove the saved project and check that Resume disappears without a failed request.
```

Start the technical plan with `[Proposal](proposal.md)` and the visual plan with `[Proposal](proposal.md) · [Design](design.md)`. Include substantive prose. Use ordinary inline Markdown links to existing local files for navigable code and test references. Put planned paths in backticks until the files exist. A URL, a comment or a code example cannot establish a required link. The validator checks local file destinations, not external URLs or heading fragments. Keep assets outside this directory.

```sh
pnpm artifacts graph home
pnpm artifacts:validate
```

For npm use `npm run artifacts -- graph home` and `npm run artifacts:validate`. Run these commands in the task tree. Run workflow transitions from the initiating checkout. Use `--scope ui` for interface tasks and record the usual `--ds` decisions and observed results.

## What the workflow enforces

1. Use the documents for material changes. The workflow requires them for large tasks, high adaptive risk and UI changes. Small local fixes can use their reproduction and focused evidence. Research can use findings. A change directory opts into validation even when the task would otherwise be small.
2. On feature requirements, check intent and capture the proposal hash and scenario titles. Design accepts the linked set, including UX for UI scope. Bug fixes and improvements with documents accept the proposal at design. A changed accepted decision requires returning to its owner with `workflow back`. Missing documents, unexpected side files or broken links block acceptance.
3. Stage cards supply local file paths, hashes and the accepted graph reference. The worker reads the current documents and scoped skills. Graphify builds a directed graph from the declared edges. Every node must reach the change. The runner checks the exported edges and stops on a missing tool or broken graph. Graph connectivity cannot prove that the prose describes the right product.
4. Name an automated test `[home] Resume with keyboard` for the first scenario. Keep existing manual evidence and independent review requirements. Successful verification links the observed evidence to its scenario and candidate revision. Even a small task without documents gets a revision graph. Research gets a graph at findings.
5. The task tree contains the derived `graphify-out/changes/home/graph.json`. Successful verification saves a separate evidence graph beside `.work/reports/home/report.md` in the initiating checkout. The report links to that graph after cleanup. Keep these outputs private. The graph contains identifiers, titles, references and hashes. The adapter does not send source bodies, chats, manual notes or screenshots to a provider.

```mermaid
flowchart RL
  UX[UX] --> D[Design]
  UX --> P[Proposal]
  D --> P
  P --> C[Change ID]
  S[Scenario] --> P
  E[Observed evidence] --> S
  E --> R[Revision]
  R --> C
```

## Upgrade from 0.7

Finish open tasks with their original runner. Preview and apply the [managed upgrade](extension-layer.md). The updater preserves product-owned manifests and historical records. Install Graphify locally and in CI. Add these entries under `scripts` in the consumer package.

```json
{
  "artifacts": "node .agents/scripts/artifacts.mjs",
  "artifacts:validate": "node .agents/scripts/artifacts.mjs validate"
}
```

Remove the old specification script, CLI dependency and obsolete CI calls. Refresh the lockfile with the existing package manager. Move any still-relevant intent and scenarios to proposals and visual decisions to UX. Keep previously accepted material as historical evidence. Remove obsolete profile keys and keep Graphify enabled. Check the generated graph and run full project CI before integration. To roll back, restore the previous runner, configuration and lockfile together.
