# Agent development

See [stage cards and Codex execution](workflow-architecture.md) and [npm adoption](npm-adoption.md).

## Native CLI

Package commands including workflow, roadmap, plan and artifacts use Rust by default. The first invocation builds the locked workspace in `.agents/cli` with Cargo. Run `pnpm native:build` to prebuild the release binary. Use `pnpm native:test` for Rust tests. The generator ships the workspace with the workflow engine.

In BroccoliHarness, both `pnpm check` and `pnpm check:ci` run the locked Cargo targets. **Harness tests** covers CLI units, **Workspace tests** isolates Workspace units and **Rust tests** runs integration targets. Every lane requires a successful exit and at least one passing case. Older checkouts without the native Workspace keep their existing commands. The JavaScript fallback uses the same inventory. Generated projects retain their backend and web checks.

Use `pnpm native:test --test harness_flows` for CLI journeys, `pnpm native:test --test runtime_contracts --test project_contracts` for runtime and compatibility contracts and `pnpm workspace:test` for the server. Tests call Node for browser automation, package tooling and JavaScript APIs. The separate full CI step runs the `bootstrap` Cargo target with `--ignored` after building the browser client. This creates a disposable project, checks its installed commands and real browser journeys, and verifies recovery evidence and private feedback.

```sh
pnpm native:build
BROCCOLI_NATIVE_ONLY=1 pnpm workflow status my-task
pnpm native roadmap check
BROCCOLI_USE_JS=1 pnpm roadmap check
```

The launcher rebuilds missing or stale binaries before dispatch. A failed build stops the command. Cargo is discovered on PATH or in the Cargo home bin directory. Set `BROCCOLI_USE_JS=1` on a package script to roll back. Both implementations share the v1 checkpoints and roadmap. A failed write is never retried by the other implementation.

The Rust binary processes commands directly. Set `BROCCOLI_NATIVE_ONLY=1` to prohibit JavaScript rollback. External tools such as Graphify, Git, Vite, npm and project tests still run when their command requires them. Direct Node entrypoints remain available to existing consumers.

`pnpm native pack:cli --out dist` packages the host executable and the compatibility runtime. The npm launcher selects the executable on a matching OS and architecture with Node execve support. Other hosts use the JavaScript installer.

## Executable profile

The current stage and task scope determine which technical instructions to read. For example, `pnpm workflow start fix-health bugfix "Check retry behavior" --scope api,web,e2e`. The generated project includes [task scopes](../.agents/CONTEXT.md#task-scopes) and the [skill sources](../.agents/skill-sources.yaml). Stage order and role permissions stay the same across scopes.

Start from the [router](../.agents/CONTEXT.md). Four YAML files in `.agents/workflows/` define the order, and the workflow command validates transitions. The stage result records the applicable scope. Bugfix planning belongs to design. Each run has a checkpoint at `.work/<id>.yaml`, with history maintained by the CLI. Adapt the examples below to existing projects. Graphify is required for linked artifact checks. Wider source indexing and agent comparisons require separate qualification.

## Roadmap

[ROADMAP.md](../ROADMAP.md) records approved outcomes in order. The proposal owns requirements and the technical design records implementation order. Local workflow history provides stage and blocker details. The roadmap remains available in Git without that history. The lead checks the roadmap at session start. Subagents report findings to the lead.

```sh
pnpm roadmap
pnpm roadmap next
pnpm roadmap check
```

The first command shows goals and local stages. The second recommends the first item in Next whose ID is free and whose dependencies, including transitive ones, are all in Done. Both are read-only. The third validates format, duplicate IDs, missing dependencies and cycles. It also runs in `pnpm workflow check`.

For solo planning, keep free-form notes in ordinary Markdown and add one line to Ideas or Next when there is a goal. Editing the backlog requires no workflow, server or agent. Start a workflow when implementation begins.

Done records acceptance. For local prerequisites with a managed worktree, `roadmap next`, workflow start and Workspace dispatch also check that the verified commit is an ancestor of HEAD. This applies to indirect prerequisites and to starts with `--worktree off`. If an accepted task has uncommitted changes, save them on its task branch, return to verification with `pnpm workflow back ID verify "Check the final commit"`, verify and deliver again. After an authorized merge, update the starting branch before retrying. For a squash or rebase, inspect the integrated changes and reconcile the dependency with the owner. Ancestry alone cannot identify equivalent commits or detect later reverts. Without a local managed checkpoint the roadmap remains usable and the lead confirms availability manually.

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

After verify, the final pass at deliver checks the candidate and moves the row into Done with the check and date. Keep accepted documents in place. Publication is a separate decision. A back transition reopens the row in Now and requires another verify before delivery. Without Git, compare candidate files manually as well. Save the roadmap with the work. Use one lead and one writing directory. If a write was interrupted, reconcile the roadmap and history, ensure no write is active before deleting a leftover `.work/roadmap.lock`, and recover the last confirmed stage.

## Selecting a workflow

The lead inspects the task and chooses a route and execution mode. One developer may use several agents. Respect explicit choices. Use Solo for work one agent can safely complete, Auto for selective delegation and Team when distinct owners need to coordinate. An omitted mode still defaults to Auto.

For a small local change, combine analysis with task start. Check the expected behavior, reproduce the defect or measure the baseline, and identify a direct fix first. The [compact example](../.agents/CONTEXT.md#commands) uses `--mode solo --size small` to enter implement. Run the usual implementation pass, verification and delivery pass. The lead does not assign work to itself at each stage.

The CLI retains the full route for research, custom stages, explicit roles and scopes outside backend, web, Vite and end-to-end tests. Existing scenario titles are pinned on compact start. UI changes still require design evidence. Returning to an earlier planning stage with `back` or reclassifying a bugfix restores full planning under the same ID. To use a staged Solo route from the start, omit size. Existing checkpoints keep their current stage and open assignments.

## Role assignments

| Role | Stage | Output for the lead |
| --- | --- | --- |
| [lead](../.codex/agents/lead.toml) | discovery, deliver, findings and transitions | Goal, scope, agreed change artifacts and decision on evidence |
| [analyst](../.codex/agents/analyst.toml) | requirements, collect | Scenarios, sources, gaps and requirements text |
| [architect](../.codex/agents/architect.toml) | design, compare | Design, contract, options and rollback |
| [implementer](../.codex/agents/implementer.toml) | diagnose, implement | Reproduction, change and before/after tests |
| [qa](../.codex/agents/qa.toml) | baseline, verify | Measurements and evidence for each criterion |
| [explorer](../.codex/agents/explorer.toml) | feature and improvement discovery, bugfix diagnose, research collect | Call map with files, symbols, owner and tests |
| [contract](../.codex/agents/contract.toml) | verify, research compare | Compatibility matrix for API and clients, errors and migration |
| [reviewer](../.codex/agents/reviewer.toml) | verify | Independent findings on acceptance and implementation quality |
| [release](../.codex/agents/release.toml) | deliver | Release readiness and recovery steps |

Each role's TOML sets its model and reasoning effort. The [model guide](agent-models.md) includes a per-assignment rubric and a cost comparison.

The first five roles own stages. The last four provide additional checks based on risk. Analyst, architect and the four supporting roles are read-only. Subagents report to the lead. The lead writes checkpoints and approved change documents and decides when to advance.

`pnpm workflow roles STAGE [SCOPE,...]` lists possible assignments. `pnpm workflow status ID` takes the route and start options into account. API and MCP suggest contract. A missing scope shows every option for the stage. Explicit `--roles` takes precedence. For example, require contract for TypeScript decoder changes with `--scope web`.

```sh
pnpm workflow start map-health research "Check health consumers" --mode solo --scope api,web --roles explorer,contract
pnpm workflow pass map-health "Scope is the health response and its consumers"
pnpm workflow work map-health lead explorer "Trace the handler and response handling"
# Record actual findings and links after reading the code.
pnpm workflow finish map-health lead "Call and test map checked against source"
pnpm workflow status map-health
```

At collect, the lead also accepts the analyst's result. After advancing to compare, record contract work and findings in the same way. In Solo, only explicitly requested supplemental checks need separate assignment records using the ID `lead`. These are self-checks. Auto defaults to medium work and delegates early. The lead can still self-check when the client or the user limits delegation. Team requires a distinct specialist for each stage owner other than lead and each mandatory additional assignment. The CLI records submitted IDs and results. The lead starts and identifies agents in the client.

Without `--roles`, additional checks are suggestions. A required assignment needs `work` and `finish` at the same revision as the transition. In Team, the primary role must also finish at that revision. At verify in Team, QA's work, finish and transition must all share one revision even without extra roles. Repeat checks after `back`, `resume`, cancellation or revision changes. Without Git, check file contents manually. If a report finds a defect, fix it or block. The lead evaluates whether the report's claims hold. Publishing requires separate authorization.

### Auto delegation

Choose the size at discovery or diagnosis. The default is medium. Start a large change with `pnpm workflow start change-search feature "Improve search" --size large --roles reviewer`. The lead launches agents in the client and records their actual IDs.

| Auto size | Choose it for | Expected work |
| --- | --- | --- |
| `small` | One focused change with an obvious check | The lead can work alone |
| `medium` | A change with a substantial independent question or implementation slice | Delegate one such assignment early |
| `large` | Several components, competing designs or material risk | Split the work and reserve an independent check. Use at least two distinct specialists |

The CLI reports distinct non-lead IDs with finished assignments across the task. These counts guide scheduling only. They cannot prove that a model ran or that the work passed review. If delegation is unavailable, record the limitation in the lead assignment and continue. Solo and Team keep their existing rules.

### Role sources

Each TOML uses `# parent:` comments with links to pinned versions. The [registry](../.agents/role-sources.yaml) records each contribution and the [notices](../.agents/licenses/) preserve attribution. `pnpm roles:check` checks TOML, permissions and references locally. `pnpm roles:updates --json` checks pinned files and root licenses against GitHub. Exit code 0 means a match, 2 requires review, and 1 means the check was incomplete. Provide a read-only GH_TOKEN if needed. Carry changes into products from BroccoliHarness after review.

## Component responsibilities

| Component | Purpose | Read and write locations |
| --- | --- | --- |
| BroccoliHarness | Versioned standard, contracts, templates and skills | This repository. Each product records its adopted version and local differences |
| `AGENTS.md` and ICM | Local invariants, routing, selective context and stage checks | `AGENTS.md` → `.agents/CONTEXT.md` → selected `workflows/` and current `stages/<id>/CONTEXT.md` |
| ICM Architect | Inventory instructions, consumers and artifacts and design the structure | Use on request for setup or restructuring. Keep a map of moved files and verify existing paths. [ICM Architect](https://github.com/RinDig/icm-architect) |
| [Change artifacts](artifacts.md) | Goals, rationale, acceptance scenarios, technical decisions and planned UX | `changes/ID/proposal.md`, `design.md` and `ux.md` for UI work. Link to longer-lived ADRs in `docs/` |
| [Graphify](https://github.com/Graphify-Labs/graphify) | Check links between the accepted documents | Local, derived `graphify-out/changes/ID/graph.json`. Keep the Markdown documents in Git |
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
| Requirements | Scope and current behavior → proposal with goal, motivation, approach and acceptance scenarios | Scenarios have observable outcomes, including important errors and compatibility. The lead saves the accepted proposal |
| Design / Plan | Accepted requirements, boundaries and data → technical design, applicable UX plan and order of work | Name the data owner, contract, migration, rollback and evidence for applicable risks. Record required owner decisions and check document links with Graphify |
| Implement | Task, contract and criteria → changes and tests | Applicable static and focused checks pass. Results cover affected acceptance scenarios |
| Verify | Candidate, criteria and environment → test results | Record command, SHA, environment, outcome and evidence for each required check on the frozen candidate. Flag outstanding checks |
| Deliver / Findings | Verified results → handoff, PR or report. For release, also a release record | Record status, evidence, open items and the next action. Keep the accepted artifacts at their original paths |

## Bootstrap, discovery and handoff

1. From `AGENTS.md` and the catalog, open the route and current stage contract. Use `pnpm workflow status ID`, Git and stage inputs to confirm the active change and scope. Record the goal and criterion for a new task.
2. For a linked change inspect `pnpm artifacts graph ID` in the task tree. Read the referenced Markdown before relying on a link. Confirm code ownership with source search and an available language index.
3. Write the local checkpoint when changing stage or session. At handoff, share a sanitized report with the next owner. Include ID, route, current stage and status, links to inputs and evidence, completed checks, waiting conditions, any needed owner decision, Git SHA and branch, and one specific next action.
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
    result: Implementation complete, scenarios in changes/add-project-export/proposal.md
  - at: "2026-12-20T10:05:00.000Z"
    stage: verify
    action: block
    status: blocked
    revision: uncommitted
    result: Restore the synthetic fixture and rerun verification
```

### Linked artifacts

For material changes run `pnpm artifacts init ID` once in the task tree. Include `--ui` for interfaces. Implementation workflows require the documents for UI work, large tasks and high-risk adaptive plans. Research does not require these files. Follow the [artifact guide](artifacts.md) and use the same ID as the workflow and roadmap. Small local edits may use the checkpoint and a focused regression test.

| File under `changes/ID/` | What it owns | Required links |
| --- | --- | --- |
| `proposal.md` | `## Goal` explains the desired outcome, `## Why` states the problem and `## Approach` justifies the choice. Add user stories or behavioral rules and testable `### Scenario: title` examples | Entry point |
| `design.md` | Planned technical solution, dependencies, implementation order, risks and checks | `[Proposal](proposal.md)` |
| `ux.md` for UI | Visual hierarchy, interaction, responsive and accessibility decisions, including error states | `[Proposal](proposal.md)` and `[Design](design.md)` |

The analyst and architect can return drafts to the lead for approval. At requirements the feature route checks the proposal. Complete the linked documents before leaving design. The runner compares accepted content hashes on later transitions. Return to requirements to revise a feature proposal, or to design to revise the technical or visual plan. Validate with `pnpm artifacts:validate` and inspect the graph for the change. A broken link calls for correcting the source Markdown. A changed requirement calls for revisiting the dependent design, implementation and tests. At delivery keep accepted files in place and link to the evidence in the workflow report. Git preserves earlier decisions.

### Local graph

Install `graphifyy==0.8.25` with `uv tool install graphifyy==0.8.25` in development and CI. Ensure the executable is on PATH. The artifact graph runs locally without hooks or model calls. Inspect one change with `pnpm artifacts graph ID`. A linked graph confirms relationships between documents. Reviewers still check the meaning of decisions and compare implementation with observable acceptance criteria.

For a separate source index, qualify the allowed paths, tool version, revision and freshness first. Exclude environment data, keys, customer data, copyrighted originals, binaries, generated output, evidence and symlinks. Get explicit permission before enabling semantic processing, shared graphs, MCP or hooks. See [Graphify privacy](https://github.com/Graphify-Labs/graphify#privacy).

## Research tools

Start a separate research task with `pnpm workflow start compare-retry research "Compare recovery after a lost connection" --scope search,analogs`. Use `pnpm workflow skills collect search,analogs` to preview installed skills. With the recommended bundle, Agent Reach guides source discovery. REA guides comparison of product behavior and authorized artifacts. The workflow selects instructions and leaves external tools, accounts and browser sessions unchanged. Record source links, versions, direct observations and gaps in the findings.

## Verification plan

On entry to implementation, inspect `verificationPlan` with `pnpm workflow status ID`. Each approved proposal scenario maps to its test title, starting fixture and expected evidence. Give reviewers concrete inputs and an observable result in the proposal.

```markdown
### Scenario: Recover a saved book

- Fixture: One saved book and a lost response to the first request.
- Evidence: After retry and reload the library contains one copy.
```

These optional bullets describe test setup and expected observations. Keep private data out of them. Without bullets, the plan assumes an isolated checkout and a passing named test. Tasks without named scenarios start with the task goal and project checks. A first proposal added during implementation supplies named criteria on the implementation pass.

Adaptive file hints forecast the initial groups. Without reliable hints expect full CI. Each verification attempt compares the selected groups with the forecast and records additions, removals and the selection reason under `checkChanges`. Read them in `pnpm workflow report ID`. For example, a web and backend forecast can drop the Rust group when the final diff touches only the web client. A full run supersedes separate groups. Criteria remain in force even when the diff shrinks.

The forecast never supplies pass evidence or changes which checks run. Checkpoints created before planning can still verify without a forecast. Revisit the approval stage to change agreed scenarios.

## Scenario evidence

For a small change, put the task ID in the ordinary test title, for example `[add-task] Reject blank titles`. The agent can do this while writing the test. Run the usual `pnpm workflow verify add-task "Checked blank titles"`. No additional command, manifest or backlog fields are needed.

- For a proposal, use the exact title in each `### Scenario: ...` heading after the task prefix. Keep titles distinct. If requirements change, return to requirements for a feature or design for a fix or improvement. Commit the proposal with the implementation and tests.
- Without proposal scenarios, one passing test with the task prefix and a descriptive title covers the task. New workflows require this for declared application scopes or detected implementation edits under `apps/`, `e2e/` or `workspace/`. Unscoped documentation, ordinary notes, research and older checkpoints keep their existing behavior.
- Node, Vitest and Playwright use the individual test title. In Rust, use the task ID as the test module and the scenario as the function name, both in snake case. For example, `mod add_task` containing `#[test] fn reject_blank_titles()` produces `add_task::reject_blank_titles` in the standard Cargo test harness. A Rust name that would match two scenario titles cannot satisfy either one.
- Before installing dependencies in an isolated standard product, evidence preflight checks literal Vitest and Playwright titles in JavaScript and TypeScript test and spec files. For npm, configure the reporter on the selected script that runs the workspace tests. A separate root coverage script may collect a different suite. Use `--full` if the selected groups omit the required suite.
- Discovery cannot prove a pass. Computed titles, possible Rust modules, custom runners and shared batches can require the final results to resolve attribution. A preflight failure lists the missing task title or reporter. Repair the test or check profile and retry verification.
- The existing report lists the matching test, suite, revision and whether the result was run or reused. A successful build, skipped test, different task or free-form verification note cannot supply missing proof. For a test outside the selected suites, use `--full`. After a failed attempt, correct the work and use the existing retry flow. A changed candidate needs a new verification.
- Add a supplementary observation with `--manual "Voice input=On-device dictation submitted one title"`. Without a named scenario use `--manual "Observed one title on the device"`. Each application scenario still requires a passing test. Put observations before `--full`.

### Shared verification and retries

For related managed worktrees, start the tasks from the same local HEAD. Run the usual `pnpm workflow verify ID "Evidence"` and delivery pass for each. Let the planner select focused checks where eligible. Keep shared and unknown changes on their normal full path. No temporary project selectors are needed.

```sh
pnpm workflow series save-item filter-list
```

This native command **merges** 2–32 distinct delivered tasks in argument order. It requires Git 2.38+ and a configured commit identity. Keep the original branch at the starting commit with only unstaged roadmap bookkeeping. The command composes the clean verified tips as merge commits and runs fresh full CI once on the combined revision. Each member must satisfy its own evidence requirements. Check the integration rows for the tested SHA and shared evidence. A conflict, changed input or failed gate stops integration and keeps the member trees. Correct the affected task and verify it again before retrying. Each retry starts fresh.

On success the base fast-forwards once to the tested commit and normal cleanup runs for each task. After an interruption, check `git merge-base --is-ancestor VERIFIED_TIP HEAD` for each tip and retry `pnpm workflow cleanup ID` for integrated tasks. The JavaScript fallback has no series command. Single-task merge remains available.

Use [local acceptance history](acceptance-integrity.md), [application probes](application-proof.md) and [browser review](ui-review.md) together. Only the lead can advance workflows. For multiple tasks already integrated in one checkout at verify, pass one JSON array. Include the complete `ds` object for each UI entry.

```sh
pnpm workflow batch '[{"id":"save-item","note":"Saved once and reopened"},{"id":"filter-list","note":"Filtered persisted values"}]'
```

The batch forces full CI and shares the raw successful run in memory only for matching checkout, candidate, baseline, environment, toolchain and check inputs. Every task retains its own gate, report and delivery. A missing scenario blocks its task and sets a failing process exit code. Deliver passing tasks separately. Only recorded roadmap moves of verified peers may intervene. Recheck after edits. Use the individual verify command for changed expectations.

After a failed suite, preserve the original error and compare the affected tests with the original requirement. When test sources, snapshots or test configuration change, an independent reviewer must examine the new assertions on the same revision. Record the reviewer with `workflow work ID PERSON reviewer "Compare original requirement"` and `workflow finish ID PERSON "requirements-preserved One saved row still required after reload"`. Supply the actual rationale via `--expectation-change "Count persisted records instead of requests"` after `--ds` and before any `--manual`. This forces a fresh full run. Return defects to implementation with `workflow back ID implement "Reproduction and screenshot location" --defect "Scenario"`. Keep failed captures and retest the corrected candidate.


### UI acceptance

Read all routed UI skills in full. Follow the [design system JSON contract](../.agents/CONTEXT.md#design-system) for `--ds`. Inspect the current narrow and wide screenshots and exercise the changed flow through its actual outcome and recovery. Block on defects or missing evidence. Manual scenario exceptions and cached tests still require this review.

The report keeps the two reviewed PNGs separately from automated captures. The workflow checks dimensions, file integrity, freshness and the declared outcome. The reviewer owns the comparison with the design and the actual interaction. After upgrading an active task, return to design for a legacy free-text decision or to verification for missing captures.

Test titles link results to requirements. Review assertions for relevance. The runner trusts the project's tests and reporters. A custom runner can supply matching titles in the successful step's `passedTests` array in the existing timing file. When updating existing projects, transfer the shared runner modules together, including `scenario-evidence.mjs` and `test-results.mjs`.

## Module checks

In a standard product, run one self-contained suite from the project root during development. These commands select existing package scripts and do not approve a workflow.

```sh
sh .agents/cli/run.sh check-runner product module cart unit
sh .agents/cli/run.sh check-runner product module cart contract
sh .agents/cli/run.sh check-runner product module cart browser
sh .agents/cli/run.sh check-runner product module cart
sh .agents/cli/run.sh check-runner product module --all
```

Name each root package script `test:module:<slug>:<kind>`. Use a lowercase letter followed by lowercase letters, digits or hyphens. Choose `unit`, `contract` or `browser` for the kind. For example, `test:module:cart:unit` can run `node --test tests/cart/unit.test.mjs`. A browser script must start its own required services or build its own assets. Selection skips unrelated builds and any setup in other steps.

Register each script exactly once in the [project checks](extension-layer.md). For pnpm, an example `.broccoli/checks.json` is

```json
{
  "check": ["test:module:cart:unit", "test:module:cart:contract"],
  "ci": ["test:module:cart:browser"]
}
```

For npm, add the names to the existing CI lanes and keep reporter settings on the original scripts. The selector checks all registrations before dispatch. Unknown modules, empty selections and missing registrations fail. Omit the kind to run every registered suite for one module. Use `--all` with an optional kind to run across modules. Full CI still runs shared gates and builds.

Each module step gets a fresh `BROCCOLI_FIXTURE_DIR`, including during full CI. Write mutable fixtures there and close child processes before returning. The runner removes that directory after success or failure. The checkout, network ports and external databases remain shared. Allocate separate ports and database namespaces in the scripts that use them.

### Select affected tests

For development in a standard product, compare the checkout with a known ancestor. Pass the full commit ID. For example, to include the changes on a topic branch since it diverged from main, run

```sh
sh .agents/cli/run.sh check-runner product affected "$(git merge-base main HEAD)"
```

Add a `broccoliImpact` object to the root `package.json`. Give every registered test module an entry. Use exact repository-relative files or directories ending in a slash. List the providers each module uses in `dependsOn`. This example assumes that the project has registered module scripts for all four names.

```json
{
  "broccoliImpact": {
    "model": { "paths": ["src/model/"], "dependsOn": [] },
    "cart": { "paths": ["src/cart/", "shared.json"], "dependsOn": ["model"] },
    "checkout": { "paths": ["src/checkout/"], "dependsOn": ["cart"] },
    "search": { "paths": ["src/search/", "shared.json"], "dependsOn": [] }
  }
}
```

A model edit selects model, cart and checkout. A change to `shared.json` selects both owners and checkout through cart. A move includes the old and new paths. The command considers committed changes, staged files, working edits and non-ignored untracked files. It prints the reasons for selection and runs the selected modules' registered suites in their original CI lanes.

An unknown path, changed check configuration, incomplete map, merge, empty comparison or unavailable base triggers the full product inventory. A failing selected test fails the run immediately according to its lane rules. The runner never retries that failure as a planning fallback.

The map is a project declaration. Keep dependencies and shared contract ownership current when adding consumers. An omitted edge can hide a regression from a development run. Run full CI for integration and release. This command does not change workflow acceptance or count as verification evidence.

## Verification levels

Run workflow commands from the initiating checkout. Install dependencies once in a new development tree before local tests. The lead owns verification. Implementers run targeted tests and QA checks gaps in the same candidate. Avoid running `pnpm check`, then `pnpm check:ci`, then verification. Full CI already includes all project checks.

| Command | Use |
| --- | --- |
| `pnpm workflow quick ID` | Optional feedback during implementation or verification. Check the roadmap, linked artifacts and changed documentation, plus product profile, workflow, changed web files and Rust formatting where applicable. Runs in the task tree and cannot approve a change. |
| `pnpm workflow focused ID` | Optional isolated preview for a low-risk diff at implementation or verification. A full-only plan directs the lead to verify. |
| `pnpm workflow verify ID "Evidence"` | Required at verify. Select the minimum checks automatically and preserve the existing assignment and UI evidence requirements. |
| `pnpm workflow verify ID "Evidence" --full` | Force a complete run. Put `--full` last, after any `--ds` evidence. Use for release and any risk outside the file rules. |
| `pnpm check:ci` | Standalone full suite for CI, clean setup and integration. |

For `web`, `ui`, `vite`, `backend`, `api`, `async`, `e2e`, `ai` or `mcp` scope, a reliable Git comparison showing no changes or only documentation and change documents blocks verification. This includes documentation assets under `docs/`. Interactive HTML, CSS and JavaScript or TypeScript demos there count as implementation. When an in-place task starts with local edits, a fingerprint keeps unchanged inherited edits from counting as new work. This applies to focused checks and `--full`. Check the task worktree and use `pnpm workflow back ID implement "Missing implementation"` to correct the candidate. Use the route alone for ordinary documentation. If the comparison is unavailable, the legacy full CI fallback applies. Always verify the requested behavior separately. A changed source file alone cannot establish it.

Selection uses the starting Git commit, later commits, the index, local edits and new non-ignored files. A rename counts both paths. The runner combines these groups.

- README, CHANGELOG, ROADMAP and Markdown under docs get roadmap, artifact validation and Markdown checks. The Markdown check covers UTF-8 text, conflict markers and simple local Markdown links.
- Product CSS, TypeScript and TSX in `apps/web/src` get web checks, a build and the browser suite. The starter uses one Playwright invocation for all four tests with isolated contexts. The API and Vite run on 3100 and 5173.
- Rust domain code in `apps/backend/src/domain` gets formatting, locked Clippy and workspace tests. The starter's combined API entry point gets full CI. Product code checks include profile and workflow validation.
- Harness Workspace code gets its own tests and build. Template, generator and shared runner changes get full CI.
- Unknown, empty or unreliable diffs, missing Git history, custom check commands, dependency files, API and security-sensitive paths, API/MCP/AI scopes and release tasks require full CI. The selector is path-based. Declare the true scope and escalate with `--full` for indirect effects, including access changes in ordinary files.

Adaptive starts fingerprint inherited changes by path. Planning ignores unchanged inherited files and includes later edits to the same path. Verification still checks the composed candidate. Merged history and an unavailable or non-ancestor base require full CI. A merge keeps the entire diff in risk assessment. Focused checks run selected documentation, profile, workflow and formatting checks before expensive suites. Independent checks in a batch run together.

Adaptive failure notes compare failed checks with the latest isolated verification at the same level on the exact clean base, when available. A matching check name can have different causes. Compare logs before attributing a failure. If the base failure is unconfirmed, reproduce the check in a separate clean checkout of the base. Keep unrelated repairs separate and retry the candidate before acceptance.

Only successful, isolated focused checks are reusable. After a failed focused run, resume a blocked workflow and retry verification. Preflight and dependency setup run again. Independent successes retain their original timings and evidence directories. A failed low-cost check such as formatting runs before its peers on retry. A failed suite or build launches first alongside independent work. Browser builds and Playwright run fresh on partial retries. If the candidate or its evidence changed, the workflow reruns the checks. Full CI may prioritize a previously failing lane but must pass every gate. The next verify checks the candidate revision, base, plan, adaptive scope and gates, environment, tool versions, roadmap inputs and local evidence. Changed inputs, a return to an earlier stage, a block or a forced full check invalidate reuse. Full CI has no workflow result cache. If the task base or candidate uses the standard check scripts, a zero exit code also needs fresh passing results for every required check, including Markdown when applicable. The verifier reads the shared [check inventory](../.agents/scripts/check-inventory.mjs) without loading a custom runner. Custom projects with their own CI commands can still report success by exit code. An explicit failed result blocks acceptance.

After copying an isolated candidate and before installing dependencies, both verification runners check the temporary volume. The default reserve is 256 MiB. Set `BROCCOLI_MIN_FREE_MIB` to a whole number of MiB to suit the build. This is a minimum guard, not a prediction of build size. If the volume cannot be measured, verification warns and continues.

Tests that directly read a local file omitted from the candidate can fail here. The check looks for literal project-relative paths under `fixture`, `fixtures`, `projects` or `testdata` in common Rust, JavaScript, TypeScript and Python test files. Use tracked synthetic inputs or create fixtures during setup. The check does not inspect ignored file contents or resolve computed paths. It can match optional reads, so review the named file before changing a fixture.

For trusted local product work, set `BROCCOLI_CARGO_CACHE=1` on each workflow verification to retain compiler output under the task tree’s ignored `target/broccoli-verify`. The default uses a disposable target. An explicit `CARGO_TARGET_DIR` normally takes precedence. For Rust sources using `env!("CARGO_MANIFEST_DIR")`, verification redirects shared target overrides and opt-in caches to a fresh temporary output directory. With no environment override the runner uses the candidate’s ignored `target/` directory when safe and a disposable sibling directory otherwise, even when Cargo configuration specifies an external directory. This also bypasses the opt-in cache for generated projects containing the Rust policy test that embeds the manifest path. Explicit command-line target flags and separate intermediate build directories are outside this check. Safe relative targets such as `target` stay local to the candidate. This prevents a binary built in one checkout from writing into that checkout when run from another. It leaves the original cache untouched. CI environments and release tasks bypass this helper. The first build logs `Cargo artifacts: cold`. A warm run offers compatible output to Cargo, which checks freshness and reruns the requested commands. A failed test can leave reusable compiler output. Each full run still requires fresh results from every gate.

The helper separates tasks, base revisions, platforms, toolchains, root manifest, lockfile and build settings. A changed file inventory starts a fresh build directory. A busy or unsafe root falls back to the isolated build. This local metadata check assumes a trusted checkout and user account. Remove `target/broccoli-verify` when the task is idle to discard old outputs and interrupted runs.

The monitor and report show elapsed time, the selection reason and step results. Parallel steps overlap. Reused steps show their original cost. The API builds alongside the web client before Playwright starts, so the browser measurement excludes cold compilation. The roadmap distinguishes focused completion from full CI. A local `workflow merge` runs full CI on the final commit if acceptance was focused. For external merges require the full Check workflow on the proposed revision in repository settings. Release tasks use `--roles release` or `--full`.

### Harness performance budgets

The native Harness runner compares each fresh, expensive gate with the following initial local budgets. A value strictly above either limit emits a performance warning with the gate, observation and limit. Warnings leave the check status and acceptance evidence intact. Test failures still block delivery. These limits apply to Harness checks, including standalone full CI, and do not transfer to generated project gates.

| Gate | Elapsed seconds | CPU seconds |
| --- | ---: | ---: |
| Harness tests | 240 | 700 |
| Rust tests | 200 | 400 |
| Workspace tests | 170 | 120 |
| Workspace build | 25 | 15 |
| Generated project and browser | 150 | 450 |

Elapsed time measures each lane's individual commands. Parallel commands overlap. Use the workflow's full duration for total latency. CPU time is user plus system time returned by the kernel for the specific child PID on macOS and Linux. This can include child processes it waited for and can exceed elapsed time. Detached work, in-process checks and other platforms may have no measurement. Missing CPU is unknown. Reused checks retain their provenance and incur no new measurement.

For a standalone profile, point `BROCCOLI_CHECK_TIMINGS_FILE` at a fresh absolute file outside the checkout and run `pnpm check:ci`. The native runner appends JSON lines with `durationMs`, optional `cpuMs`, and for budgeted checks `elapsedBudgetMs` and `cpuBudgetMs`. The workflow report displays fresh CPU measurements and flags overruns. The JavaScript fallback and older reports can omit the new fields.

The initial limits are warning thresholds for a 10-core development Mac. Compare repeated full runs of the same revision with equivalent dependency caches, clean targets and no competing benchmarks. Check failure and test counts first. Investigate the gate with the largest repeatable increase. Recalibrate `harness_budget` in the Rust check runner and this table together when runner class or inventory changes. Keep test coverage and independent evidence checks intact.

## Task worktrees

Start from the project root on a local Git branch with at least one commit. For feature, improvement and bugfix routes, `pnpm workflow start ID ROUTE "Goal"` creates `.work/trees/ID` on `codex/ID` from HEAD. Existing local edits stay in the initiating checkout. Use `--worktree off` at start when they belong to this task. Research, existing checkpoints without a managed tree, detached HEAD and projects before the first commit keep their current checkout.

Run workflow, feedback and roadmap commands in the initiating checkout. Run edits, artifact validation, dependency installation and focused tests in the printed task directory. Use `pnpm workflow status ID` to locate it again. The initiating checkout owns the checkpoint, shared roadmap, report and feedback. For managed tasks, unrelated roadmap rows can change while CI runs. The task and its dependencies must still match.

Use `pnpm preflight` or `node .agents/scripts/preflight.mjs` before installing dependencies to diagnose Node, pnpm, Cargo and rustc. The check can find Cargo in the user installation directory and adjusts PATH for its children only. Resolve the reported prerequisite and resume a blocked task before retrying.

At verify, a committed Git root gets a second, disposable worktree. Verification mirrors staged, unstaged, deleted and non-ignored untracked files, installs dependencies from the frozen lockfile and runs the selected checks. Keep secrets out of tracked and untracked inputs. Ignored local files stay behind. Unsupported submodules, index conflicts and links outside the tree block isolation. A changed candidate requires another verification. Disposable trees are removed on success and failure. Without a committed Git root, verification runs in place.

Delivery never commits, merges or pushes automatically. When authorized, commit the final candidate before verification and use `pnpm workflow merge ID` after delivery for a local fast-forward on the original base branch. This checks the verified commit and removes the clean task worktree. For an external merge, update the local base and run `pnpm workflow cleanup ID`. Delivery, status for a completed ID and the next workflow start also check for merged tasks. `pnpm workflow cleanup` checks all managed tasks. For automatic cleanup after external merges on local `main`, the repository owner can add the following to an executable `post-merge` hook in the active hooks directory. Preserve existing hooks. The installer leaves Git configuration unchanged.

```sh
if [ "$1" = 0 ] && [ "$(git symbolic-ref -q HEAD)" = refs/heads/main ] && [ -f .agents/scripts/task-worktree.mjs ]; then
    (
        unset $(git rev-parse --local-env-vars)
        node --input-type=module -e 'import { sweepTrees } from "./.agents/scripts/task-worktree.mjs"; sweepTrees()'
    ) || echo "Retry pnpm workflow cleanup" >&2
fi
```

Remote merges take effect here once the local base advances. After a rebase or a reset, run cleanup explicitly.

Cleanup requires a completed task, matching worktree and branch, a clean checkout and a tip reachable from the recorded base. It keeps the report. After removing the checkout it deletes only the matching merged local task branch at the recorded tip. It leaves remote branches, changed tips, branches checked out elsewhere and old branches without ownership evidence alone. A pending receipt in `.work/cleanup-ID.pending` lets cleanup resume after interruption. The reported byte estimate comes from `du -sk` after archiving evidence. Shared blocks and hard links may reduce the actual space recovered. Shared caches outside the checkout stay in place.

 Only merge requires current acceptance evidence. After integration, cleanup moves ignored root `.work/` and `graphify-out/` directories into a unique `.work/archives/ID-UUID/` in the initiating checkout. Inspect the printed archive path if an interrupted move needs recovery. Other private files and nested task trees block removal. It preserves ignored private files such as `.env` and local evidence. Dependency and build directories such as `node_modules` and `target` are disposable. A squash merge may require manual review because Git cannot prove ancestry. Resolve the reported issue and retry cleanup. Never force removal of a worktree with unsaved data.

## Workflow reports

Open `.work/reports/ID/report.md` in a Markdown preview. The workflow writes it after each verification attempt, including failures, and after the final pass. Refresh the report at any stage with `pnpm workflow report ID`. This reads the local checkpoint without changing the task or running checks. The report shows the goal, stage and agent results, revisions, check outcomes and screenshot evidence. Research and older tasks can have text only.

During `pnpm workflow verify ID "Evidence"`, the CLI gives new runs a fresh absolute `BROCCOLI_EVIDENCE_DIR`. Reused results reference their original evidence. In the harness, the temporary product writes to the same directory before cleanup. Each attempt keeps its own images. The starter checks focus, pending state, an intercepted failure and recovery against the local backend at 390 and 1440 pixels.

In a generated project, import `captureStep` from `./evidence` in an E2E test. After asserting a state on a synthetic page, describe what the action achieved. For example, after asserting that the retry button has focus and is enabled, record the step.

```ts
await captureStep(page, "retry-390-3", "Disconnect the test service",
  "Allow keyboard retry.", "The retry button is enabled and focused.");
```

Use a unique lowercase slug with a step number per viewport and scenario. Without a capture directory the helper skips the screenshot. It writes a PNG and matching JSON with `action`, `expected` and `observed`. Only these annotated steps appear. A failed assertion can stop a scenario before the next capture. A missing image is flagged when the annotation survives. Check the latest attempt and inspect every frame. Describe uncovered states in the handoff.

Keep the ignored folder private. Use synthetic data and sanitized workflow notes, since the report includes results and full viewport images. Exclude credentials, private pages and traces. Review the Markdown and images before any authorized sharing. Keep relative image paths intact. A report write failure leaves the checkpoint intact. Fix storage and regenerate the report. Deleted screenshots require another verification run.

## Workflow feedback

Every checkout has its own ignored `.work/feedback.jsonl`. The first recorded event creates the file. No hook, model, network connection or extra configuration is required. The generator copies the commands and starts with an empty history.

```sh
pnpm feedback report
pnpm feedback review
pnpm feedback add retry-order correction setup.order "Show the setup step before the first check."
```

For a reusable lesson, add `--cause "The first check ran before dependency setup"` and `--proposal "Run preflight before setup and test a missing tool"` together. Each field accepts one line up to 240 characters. Review shows these details locally. After a setback or recovery the workflow reminds the lead to record useful lessons. Confirm the cause or leave both fields out. Avoid duplicate entries.

Local reports distinguish `verify.preflight` and `verify.isolation`. Version 1 exports count both under `verify.failed` so older collectors can read them. Observation text, causes, proposals and custom keys stay local.

After a checkpoint is saved, the workflow records blocks, resumes, returns to an earlier or current stage, reclassifications, verification and task completion. Records include time, task ID, stage, harness version, category and pattern. A failed check produces `verify.failed`. A successful check that changed the candidate or roadmap produces `verify.changed`. A resume records the transition alone. Workflow notes, command output and conversations stay out of automatic records.

For context the workflow cannot infer, use `add` with an existing task ID, a category, a reusable lowercase key and one sanitized line of up to 240 characters. Choose `correction`, `friction`, `failure`, `missing_capability`, `success` or `suggestion`. Each invocation records an observation. Keep secrets and private data out of the arguments and the local file.

- `report` counts events and distinct tasks by category and pattern. Automatic events also distinguish stages and return destinations. Multiple attempts on one task count as one affected task.
- `review` lists recurring patterns first, with task IDs, explicit observations and suggested checks. It omits routine success events. Inspect the relevant checkpoints to establish whether the causes match. Compare a proposed fix against a control case before changing the harness.

Both commands are read-only. They ignore duplicate copies and synthetic examples, and warn about malformed lines. They never apply suggestions or send data upstream. If an append fails, the workflow warns and keeps the saved checkpoint. Counts cover recorded events only. There is no backfill. Delete the local log to clear feedback without changing task history.

### Collect from connected projects

Run these commands in BroccoliHarness. Connect each local checkout once, then use `pnpm feedback collect` for every refresh.

```sh
pnpm feedback connect ../garden
pnpm feedback connect "../reading list"
pnpm feedback collect
pnpm feedback review
```

Only explicitly connected roots participate. The harness reads each local `.work/feedback.jsonl` into memory and builds the same anonymous counts as [manual export](#transfer-anonymous-feedback). It runs no project scripts, writes nothing in the projects and never reads their imports. Older projects with this journal work without an upgrade. Newly generated projects can connect before their first event.

- `connect PATH` reuses an existing connection or assigns a free slot, skipping manual imports. If you already imported that project into slot 3, use `pnpm feedback connect ../garden --slot 3` to put that slot under collector control. Automatic collection will replace its contents. Manual imports into managed slots are blocked.
- `collect` refreshes each slot independently and displays imported totals. Repeated runs replace counts. A new project without events waits. If a project is unavailable, its journal is damaged, or a nonempty journal disappears, the previous snapshot remains in the totals. The command identifies the affected slot, continues and exits nonzero. Fix the source and rerun the same command.
- `pnpm feedback list` shows the private mapping between slots and absolute paths. Keep this output and `.work/feedback-projects.json` local. Neither is included in reports or exports.
- `pnpm feedback disconnect 3` stops collection for slot 3 and removes its local aggregate, including a manual snapshot placed under collector control. The source journal stays intact.

Connections and snapshots are local to the harness checkout. The ignored `.work/feedback-projects.lock` prevents simultaneous updates. If a process was interrupted, check that no writer is active before removing a stale lock.

### Transfer anonymous feedback

1. In a generated project, run `pnpm feedback export`. Inspect the new or refreshed `.work/feedback-export.json` before sharing it. For an older checkout that already has a feedback log, run `node ../BroccoliHarness/.agents/scripts/feedback.mjs export` from the project root with the updated harness installed alongside it.
2. In BroccoliHarness, give each project one local slot from 1 to 9999. Use the same number for every update from that project. For example, with two sibling projects run the following commands.

```sh
pnpm feedback import ../garden/.work/feedback-export.json --slot 1
pnpm feedback import ../library/.work/feedback-export.json --slot 2
pnpm feedback report
pnpm feedback review
```

Each file is a complete snapshot. A valid import replaces that slot atomically, including when the file is empty of events. Repeating the same import leaves totals unchanged. A different slot counts as another project even if its numbers match. Use the latest snapshot. There is no timestamp or project identifier to detect an older file or a slot mix-up. Remove `.work/feedback-imports/1.json` locally to forget slot 1.

The version 1 file contains a distinct task count and groups with a signal, stage, event count and affected task count. A task can appear in several groups. Only standard workflow labels are included. Custom stages become `other`. Manual notes contribute only their category, such as `note.correction`, across all stages. Task IDs, project names, versions of the installed harness, paths, timestamps, text, custom keys and screenshots stay local. Rare events can still reveal activity in a small sample. Share only the reviewed export, never the log or the whole work directory.

Both commands operate on local files. Import rejects unknown fields, labels, versions, duplicate groups, inconsistent counts and files over 64 KiB before replacing a slot. Reports keep imported data separate and rank groups by the number of slots affected. Review skips routine successes. Imported data never enters the local log or subsequent exports.

## Walk Test and harness evolution

- In a fresh session, find the route and stage contract from the root entry point and two additional reads. Check transitions, links and resume at discovery, accepted design, partial implementation, failed check and changed specification. Each stage must expose its current input, evidence and next action.
- Run paired baseline and candidate checks for Feature, Improvement, Bugfix and handoff. Save SHA, brief, model, client, access, limits and settings. Use separate agents for execution and scoring. Record acceptance, rework, recovery, freshness and retrieval relevance. Compare time, context, tokens and cost using available telemetry and record gaps.
- Accept an update when mandatory checks pass and critical criteria hold. Claims of faster work require a measurable gain on the agreed metric. Label synthetic and live runs separately.
- For recurring failures, capture a case, classify the cause, reproduce the baseline and test the smallest change on the working set and a separate control set. Submit it in a dedicated PR to the owner. Revert to the prior harness version on regression. Keep permission, test and acceptance rule edits separate from optimization candidates. Reuse existing project checks where they apply. Evaluate VERSE separately once you have project evals. [VERSE](https://github.com/wzekai/VERSE)

## Task monitor

Run `pnpm dashboard` from the root and open [127.0.0.1:4317](http://127.0.0.1:4317) to see that directory's tasks. Use a different port for another project, such as `pnpm dashboard 4318`. Stop the server with Ctrl+C. The server is read-only, unauthenticated and available to local processes. Keep the port local.

1. The lead creates a checkpoint or resumes an ID from chat. The [mode](../.agents/CONTEXT.md#mode-and-agents) determines who runs each stage. The CLI validates assignment records and transitions. The client handles starting and stopping models and accounting for costs.
2. Select a task or open a link such as `/#add-search`. The route identifies the planned role. Workflow labels the planned owner separately, shows current assignments once, and retains participants under completed and blocked stages. Expand Earlier work to inspect previous attempts. After five minutes without events, an active assignment shows No updates. Activity shows the last 100 events with a source filter. Press `/` to search by title or ID. On phones, use Escape to close the list. The screen polls every second and retains the last snapshot when disconnected.
3. The Workflow source reads lead records in `.work/ID.yaml` and works without Codex. Before pass, verify or reclassify, finish or cancel all assignments including lead. The CLI and events accept short IDs and full client paths like `/root/team/map`. Store the full ID as supplied. A damaged checkpoint appears as an isolated read error. Record brief, sanitized results since tasks are visible locally.
4. For automatic Codex events, open the project root after installing dependencies. Inspect the [project hooks](../.codex/hooks.json) and [handler](../.agents/scripts/codex-hook.mjs). Trust only reviewed definitions in the client. Codex CLI offers `/hooks`. The generator preserves permissions and global settings. [Codex hook guide](https://learn.chatgpt.com/docs/hooks#review-and-trust-hooks)
5. Workflow writes from Codex store a hash of `CODEX_THREAD_ID`. When exactly one active task matches the parent session, the handler appends time, stage, available ID and role, turn start and finish, and tool category to `.work/ID.events`. Commands, output and messages stay out of the event log. Use the Codex filter to check events. Use Workflow records when session IDs are missing, hooks are disabled or task matching is ambiguous. The lead still accepts results after a turn ends.

   **Reading execution evidence.** The [Codex hook fields](https://learn.chatgpt.com/docs/hooks) include a parent session, an optional agent ID and an active model. New records use a task-local tag derived from the parent session. The monitor labels these chats by number and keeps the raw session ID out of the UI. The main chat can cover multiple roles. A child is identified by its full agent ID within its parent chat. An assignment alone shows Launch unconfirmed. Only a matching Codex SubagentStart for that stage and attempt confirms launch. A tool call, role change or prior attempt cannot confirm it. The summary counts distinct reported child IDs per chat and those with at least one confirmed launch across the task. An unknown context cannot distinguish reused IDs.

   Model labels come from observed events. Multiple model slugs mean the client reported more than one during the assignment. Missing fields stay unknown, including for old records. Profile settings are defaults only. If all entries say Workflow only or Launch unconfirmed, check Activity → Codex and the hook settings. Restart the monitor after upgrading its scripts.
6. To upgrade an existing project, compare its AGENTS.md, hooks, scripts and template. Apply needed changes manually and preserve other handlers. Disable project hooks in the client to stop telemetry. Deleting the local event log leaves the checkpoint intact.

## Project extensions

Keep product guidance, workflows, skills and checks in `.broccoli/`. Read the knowledge files listed in `.broccoli/config.yaml` when present. Follow the [extension guide](extension-layer.md) to validate changes and preview upgrades. Preserve managed files during adoption.
