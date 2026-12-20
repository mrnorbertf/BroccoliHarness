# Agent development

## Executable profile 0.3

The current stage and task scope determine which technical instructions to read. For example, `pnpm workflow start fix-health bugfix "Check retry behavior" --scope api,web,e2e`. The generated project includes [task scopes](../.agents/CONTEXT.md#task-scopes) and the [skill sources](../.agents/skill-sources.yaml). Stage order and role permissions stay the same across scopes.

Start from the [router](../.agents/CONTEXT.md). Four YAML files in `.agents/workflows/` define the order, and `.agents/scripts/workflow.mjs` validates transitions. The stage result records the applicable scope. Bugfix planning belongs to design. Each run has a checkpoint at `.work/<id>.yaml`, with history maintained by the CLI. Adapt the examples below to existing projects. Graphify and agent comparisons require separate qualification.

## Roadmap

[ROADMAP.md](../ROADMAP.md) records approved outcomes in order. OpenSpec owns requirements and implementation tasks. Local workflow history provides stage and blocker details. The roadmap remains available in Git without that history. The lead opens [broccoli-roadmap](../.agents/skills/broccoli-roadmap/SKILL.md) at session start. Subagents report findings to the lead.

```sh
pnpm roadmap
pnpm roadmap next
pnpm roadmap check
```

The first command shows goals and local stages. The second recommends the first item in Next whose ID is free and whose dependencies, including transitive ones, are all in Done. Both are read-only. The third validates format, duplicate IDs, missing dependencies and cycles. It also runs in `pnpm workflow check`.

Format v1 allows an introduction followed by five level-two headings in a fixed order. Use blank lines and one row per outcome. Put the workflow slug in backticks. An optional `(after id, id)` clause lists prerequisites. An evidence link at the end should work from a clean clone.

```md
## Now

- `import-notes` Users can retry a note import without duplicates.

## Next

- `find-notes` (after import-notes) Search finds the imported note by text.

## Later

## Ideas

## Done
```

Starting a linked feature, improvement or bugfix moves an available Next item into Now. The lead adds new outcomes during planning. Later holds deferred work and Ideas holds proposals. Ask the owner to confirm a new priority before moving one of those items into execution. A workflow can run without a roadmap row. Give research its own ID. Its findings can refine the plan without automatically moving rows.

After verify, the final pass at deliver checks the candidate and moves the row into Done with the check and date. Release and OpenSpec archive are separate. A back transition reopens the row in Now and requires another verify before delivery. Without Git, compare candidate files manually as well. Save the roadmap with the work. Use one lead and one writing directory. If a write was interrupted, reconcile the roadmap and history, ensure no write is active before deleting a leftover `.work/roadmap.lock`, and recover the last confirmed stage.

## Role assignments

| Role | Stage | Output for the lead |
| --- | --- | --- |
| [lead](../.codex/agents/lead.toml) | discovery, deliver, findings and transitions | Goal, scope, agreed OpenSpec artifacts and decision on evidence |
| [analyst](../.codex/agents/analyst.toml) | requirements, collect | Scenarios, sources, gaps and requirements text |
| [architect](../.codex/agents/architect.toml) | design, compare | Design, contract, options and rollback |
| [implementer](../.codex/agents/implementer.toml) | diagnose, implement | Reproduction, change and before/after tests |
| [qa](../.codex/agents/qa.toml) | baseline, verify | Measurements and evidence for each criterion |
| [explorer](../.codex/agents/explorer.toml) | feature and improvement discovery, bugfix diagnose, research collect | Call map with files, symbols, owner and tests |
| [contract](../.codex/agents/contract.toml) | verify, research compare | Compatibility matrix for API and clients, errors and migration |
| [reviewer](../.codex/agents/reviewer.toml) | verify | Independent findings on acceptance and implementation quality |
| [release](../.codex/agents/release.toml) | deliver | Release readiness and recovery steps |

Each role's TOML sets its model and reasoning effort. The [model guide](agent-models.md) includes a per-assignment rubric and a cost comparison.

The first five roles own stages. The last four provide additional checks based on risk. Analyst, architect and the four supporting roles are read-only. Subagents report to the lead. The lead writes checkpoints and OpenSpec changes and decides when to advance.

`pnpm workflow roles STAGE [SCOPE,...]` lists possible assignments. `pnpm workflow status ID` takes the route and start options into account. API and MCP suggest contract. A missing scope shows every option for the stage. Explicit `--roles` takes precedence. For example, require contract for TypeScript decoder changes with `--scope web`.

```sh
pnpm workflow start map-health research "Check health consumers" --mode solo --scope api,web --roles explorer,contract
pnpm workflow pass map-health "Scope is the health response and its consumers"
pnpm workflow work map-health lead explorer "Trace the handler and response handling"
# Record actual findings and links after reading the code.
pnpm workflow finish map-health lead "Call and test map checked against source"
pnpm workflow status map-health
```

At collect, the lead also accepts the analyst's result. After advancing to compare, record contract work and findings in the same way. In Solo, the lead records each role sequentially using the ID `lead`. Auto allows self-checking and delegation based on risk. Team requires a distinct specialist for each stage owner other than lead and each mandatory additional assignment. The CLI records submitted IDs and results. The lead starts and identifies agents in the client.

Without `--roles`, additional checks are suggestions. A required assignment needs `work` and `finish` at the same revision as the transition. In Team, the primary role must also finish at that revision. At verify in Team, QA's work, finish and transition must all share one revision even without extra roles. Repeat checks after `back`, `resume`, cancellation or revision changes. Without Git, check file contents manually. If a report finds a defect, fix it or block. The lead evaluates whether the report's claims hold. Publishing requires separate authorization.

### Role sources

Each TOML uses `# parent:` comments with links to pinned versions. The [registry](../.agents/role-sources.yaml) records each contribution and the [notices](../.agents/licenses/) preserve attribution. `pnpm roles:check` checks TOML, permissions and references locally. `pnpm roles:updates --json` checks pinned files and root licenses against GitHub. Exit code 0 means a match, 2 requires review, and 1 means the check was incomplete. Provide a read-only GH_TOKEN if needed. Carry changes into products from BroccoliHarness after review.

## Component responsibilities

| Component | Purpose | Read and write locations |
| --- | --- | --- |
| BroccoliHarness | Versioned standard, contracts, templates and skills | This repository. Each product records its adopted version and local differences |
| `AGENTS.md` and ICM | Local invariants, routing, selective context and stage checks | `AGENTS.md` → `.agents/CONTEXT.md` → selected `workflows/` and current `stages/<id>/CONTEXT.md` |
| ICM Architect | Inventory instructions, consumers and artifacts and design the structure | Use on request for setup or restructuring. Keep a map of moved files and verify existing paths. [ICM Architect](https://github.com/RinDig/icm-architect) |
| OpenSpec | Behavior, change-specific architecture, scenarios and tasks | `openspec/specs/` and `openspec/changes/<id>/`. Keep long-term module boundaries and system ADRs in `docs/` and link from changes. [OpenSpec CLI](https://openspec.dev/docs/cli) |
| Graphify | Derived source and relationship index, subject to adapter support | Local index with SHA, version and input manifest. Cite verified source. [Graphify](https://github.com/Graphify-Labs/graphify) |
| Skills | Specialized guidance by role or stage | `.agents/skills/` or a platform skill. Follow project commands and invariants from the stage contract |
| Evals | Regressions in routing, resume and decision quality | Fixtures and scorer in `tests/` or local `agent-evals/`. Keep results in evidence or authorized CI artifacts. [VERSE](https://github.com/wzekai/VERSE) |

The lead owns the complete result and integration. Delegate research or independent review with explicit inputs, outputs and access limits. Give parallel writers separate files or worktrees according to project policy. For narrow, reversible work, record criteria and checks in the task or PR.

Codex and Claude share the entry point. `CLAUDE.md` imports root policy, and discovery files point to the common skills. Check discovery in fresh sessions for supported clients. The route catalog also links to skills directly. Start with Markdown, declarative routes and local validators. [ICM paper](https://arxiv.org/html/2603.16021v2)

## Routes

| Route | Sequence | Exit criterion |
| --- | --- | --- |
| feature | discovery → requirements → design → implement → verify → deliver | User or API scenario accepted with evidence. Include UX design and visual acceptance when UI changes |
| improvement | discovery → baseline → design → implement → verify → deliver | Reproducible measurement, improvement criterion and existing behavior checks. Use this route or a local variant for refactoring |
| bugfix | diagnose → design → implement → verify → deliver | Reproduction or diagnostic evidence, verified fix and regression check. Update requirements if public behavior changes |
| research | discovery → collect → compare → findings | Record answer, sources, limitations and recommended decision. Open or resume implementation separately and link the research |

## Stage Contract

Each contract has an ID, applicability, inputs and source of truth, actions, outputs, check and measurable acceptance criterion. The route defines allowed transitions. Record a required check or owner decision at the stage that needs it.

| Stage | Input → output | Transition check |
| --- | --- | --- |
| Discovery / Diagnose | Request and product rules → scope, owners, source links, risks and reproduction | Identify responsible modules and applicable requirements. Mark hypotheses separately from observations |
| Requirements | Scope and current spec → proposal and delta specs when requirements change | Scenarios have observable outcomes, including important errors and compatibility. Strict OpenSpec validation passes for the full set of artifacts |
| Design / Plan | Accepted requirements, boundaries and data → design, risk decisions and ordered tasks | Name the data owner, contract, migration, rollback and evidence for applicable risks. Record required owner decisions with the checked revision |
| Implement | Task, contract and criteria → changes and tests | Applicable static and focused checks pass. Results cover affected acceptance scenarios |
| Verify | Candidate, criteria and environment → test results | Record command, SHA, environment, outcome and evidence for each required check on the frozen candidate. Flag outstanding checks |
| Deliver / Findings | Verified results → handoff, PR or report. For release, also a release record | Record status, evidence, open items and the next action. After the final pass, the lead syncs the accepted change and validates the archive |

## Bootstrap, discovery and handoff

1. From `AGENTS.md` and the catalog, open the route and current stage contract. Use `pnpm exec openspec list --json`, Git and stage inputs to confirm the active change and scope. Record the goal and criterion for a new task.
2. To find relationships, search Graphify by symbol or path and check the matches in source. Use `rg` and an available language index for literal text, uncommitted changes or incomplete or stale graphs.
3. Write the local checkpoint when changing stage or session. At handoff, save a sanitized copy beside the OpenSpec change. Include ID, route, current stage and status, links to inputs and evidence, completed checks, waiting conditions, any needed owner decision, Git SHA and branch, and one specific next action. `tasks.md` owns the task list.
4. On resume, compare Git, active change, attached results and input versions. If they drifted, return to the first affected stage and rerun dependent checks. Preserve past results with their original revisions.

A shortened v1 example for `.work/add-project-export.yaml` follows. Read it via `pnpm workflow status add-project-export`. For a real handoff, preserve full history and record the actual revision.

```yaml
version: 1
change: add-project-export
goal: Export a project
route: feature
mode: auto
stage: verify
status: blocked
revision: uncommitted
next: Restore the synthetic fixture and rerun verification
history:
  - at: "2026-12-20T10:00:00.000Z"
    stage: implement
    action: pass
    status: active
    revision: uncommitted
    result: Implementation complete, scenarios in openspec/changes/add-project-export/tasks.md
  - at: "2026-12-20T10:05:00.000Z"
    stage: verify
    action: block
    status: blocked
    revision: uncommitted
    result: Restore the synthetic fixture and rerun verification
```

### Closing OpenSpec

Use the project's OpenSpec via `pnpm exec openspec`. Run `pnpm spec:validate` before acceptance. After successful delivery, the lead confirms that tasks and scenarios are closed. Move accepted requirements into `openspec/specs/` and original artifacts into `openspec/changes/archive/`. For a simple delta, use `pnpm exec openspec archive ID --yes`. Check the result with `pnpm spec:validate` and `pnpm exec openspec validate --archived --strict --no-interactive`. Rerun `pnpm check:ci` if the candidate changes. Keep unrelated changes open.

### Local graph

Pin Graphify and its dependencies when adopting it. The adapter must support `build`, `status` and scoped search. Start with tracked source from authorized paths. Tie the index to its revision and configuration, and check freshness after a branch change. A project may index its tracked working tree if its fingerprint includes local edits. Exclude environment data, keys, customer data, copyrighted originals, binaries, generated output, evidence and symlinks. Default to deterministic local indexing. Qualify semantic processing, a shared graph artifact, MCP and hooks separately according to permissions. The upstream `graphify` CLI ships in `graphifyy`. Check that the adapter leaves global skills and configuration untouched. [Graphify privacy](https://github.com/Graphify-Labs/graphify#privacy)

## Walk Test and harness evolution

- In a fresh session, find the route and stage contract from the root entry point and two additional reads. Check transitions, links and resume at discovery, accepted design, partial implementation, failed check and changed specification. Each stage must expose its current input, evidence and next action.
- Run paired baseline and candidate checks for Feature, Improvement, Bugfix and handoff. Save SHA, brief, model, client, access, limits and settings. Use separate agents for execution and scoring. Record acceptance, rework, recovery, freshness and retrieval relevance. Compare time, context, tokens and cost using available telemetry and record gaps.
- Accept an update when mandatory checks pass and critical criteria hold. Claims of faster work require a measurable gain on the agreed metric. Label synthetic and live runs separately.
- For recurring failures, capture a case, classify the cause, reproduce the baseline and test the smallest change on the working set and a separate control set. Submit it in a dedicated PR to the owner. Revert to the prior harness version on regression. Keep permission, test and acceptance rule edits separate from optimization candidates. Reuse existing project checks where they apply. Evaluate VERSE separately once you have project evals. [VERSE](https://github.com/wzekai/VERSE)

## Task monitor

Run `pnpm dashboard` from the root and open [127.0.0.1:4317](http://127.0.0.1:4317) to see that directory's tasks. Use a different port for another project, such as `pnpm dashboard 4318`. Stop the server with Ctrl+C. The server is read-only, unauthenticated and available to local processes. Keep the port local.

1. The lead creates a checkpoint or resumes an ID from chat. The [mode](../.agents/CONTEXT.md#mode-and-agents) determines who runs each stage. The CLI validates assignment records and transitions. The client handles starting and stopping models and accounting for costs.
2. Select a task or open a link such as `/#add-search`. The route identifies the planned role. The agent section shows current participants, latest assignment, event and time. After five minutes without events it shows a stale indicator. The log shows the last 100 events with a source filter. The screen polls every second and retains the last snapshot when disconnected.
3. The Workflow source reads lead records in `.work/ID.yaml` and works without Codex. Before pass, verify or reclassify, finish or cancel all assignments including lead. The CLI and events accept short IDs and full client paths like `/root/team/map`. Store the full ID as supplied. A damaged checkpoint appears as an isolated read error. Record brief, sanitized results since tasks are visible locally.
4. For automatic Codex events, open the project root after installing dependencies. Inspect the [project hooks](../.codex/hooks.json) and [handler](../.agents/scripts/codex-hook.mjs). Trust only reviewed definitions in the client. Codex CLI offers `/hooks`. The generator preserves permissions and global settings. [Codex hook guide](https://learn.chatgpt.com/docs/hooks#review-and-trust-hooks)
5. Workflow writes from Codex store a hash of `CODEX_THREAD_ID`. When exactly one active task matches the parent session, the handler appends time, stage, available ID and role, turn start and finish, and tool category to `.work/ID.events`. Commands, output and messages stay out of the event log. Use the Codex filter to check events. Use Workflow records when session IDs are missing, hooks are disabled or task matching is ambiguous. The lead still accepts results after a turn ends.
6. To upgrade an existing project, compare its AGENTS.md, hooks, scripts and template. Apply needed changes manually and preserve other handlers. Disable project hooks in the client to stop telemetry. Deleting the local event log leaves the checkpoint intact.
