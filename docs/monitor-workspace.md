# Optional agent workspace

**Architecture proposal · monitor-plan.** A developer opens the Broccoli task monitor with an optional extension, selects a backlog item, starts a local coding agent and talks to it in the same card through acceptance. The [roadmap](../ROADMAP.md) tracks implementation. Today [the monitor](harness.md#task-monitor) only reads local history.

## Installation boundary

Ship the workspace separately as development tooling. Reuse the monitor layout and components at build time. Give the extension its own local process, authenticated origin and explicit launch for one owner-selected checkout. Opening a project, the normal dashboard or a report never starts an agent. Connecting a project for anonymous feedback grants no workspace access.

| Mode | What the developer gets | What it requires |
| --- | --- | --- |
| Existing CLI | Roadmap, workflow, checks and reports | Existing project prerequisites |
| Existing visualization | Read-only task monitor via `pnpm dashboard` | Existing dashboard build and GET-only server |
| Optional workspace | The monitor with backlog, discussion, run controls and review | Separate installation and explicit project session. Starting an agent also needs a configured local adapter |

Keep the extension, its storage and provider dependencies out of generated manifests, product builds, CI prerequisites and deployment profiles. No new required project flag, account, server or database. Unsupported project versions stay view-only with an explanation. The base dashboard never receives credentials or write endpoints.

## One task from selection to acceptance

1. **Backlog.** Join roadmap rows to checkpoints by project and goal ID. Show tasks without runs, existing manual work, dependencies and reasons a start is unavailable. Keep order from the roadmap. Opening a card only reads data.
2. **Start.** Preview the checkout, goal, acceptance criteria, route, mode, agent, access and budget. Confirm once for the selected work. Start a free, eligible Next item or explicitly approved new Now work. Resume an existing workflow only after confirming ownership and revision. Later and Ideas require an owner priority decision. Never silently promote them.
3. **Work.** Keep the task card open as the agent advances through the project's actual route. Show the current stage, assignments, last event and outstanding questions. An agent exit closes its run. Only the workflow can deliver the goal.
4. **Discuss.** Ask a question, answer a blocker or propose a change without losing the thread. Distinguish a private note, a message sent to an agent and a change to the agreed requirements.
5. **Review.** Show the accepted brief version, changed files, diff, checks and report. Request changes or accept the exact verified candidate. The lead performs the final workflow transition. A failed transition stays visible for recovery. Publishing remains a separate decision.

The first useful release ends at `monitor-review`. It supports a single active task from the list through discussion and acceptance. Inbox and batch work can follow independently.

## Components and ownership

```text
Optional monitor UI
    ├── reads snapshots and ordered events
    └── sends typed user actions
              ↓
Local workspace service ── private journal of runs, messages and intents
    ├── project reader ── roadmap, OpenSpec, checkpoints and reports
    ├── coordinator ───── one lead per workflow, guarded project writes
    └── agent adapter ─── launch, observe, message, interrupt, reconcile
```

| Record | Authority | Invariant |
| --- | --- | --- |
| Goal and dependencies | [ROADMAP.md rules](harness.md#roadmap) and the project's roadmap reader | Keep format v1. Evaluate transitive prerequisites again before dispatch and delivery |
| Agreed behavior and implementation tasks | Project OpenSpec change where applicable, otherwise the roadmap criterion | A message becomes a requirement only through an approved edit |
| Route, stage, assignments and evidence | Project workflow CLI, `.work/ID.yaml` and workflow report | One lead writes checkpoints through existing commands. The workspace never edits checkpoint YAML directly |
| Run and discussion | Extension-owned local SQLite file outside the checkout, partitioned by project identity | One card spans many attempts. A run binds a task, brief version, checkout revision, agent and session handle |
| Agent process | Installed adapter for a supported client | Report observed capabilities and actual execution state. A checkpoint alone cannot launch a model |

Keep one project identity across managed worktrees. Bind it to the approved repository and root, and never identify a task by slug alone across projects. A local version record references the approved content and its digest. Detect external edits by rereading files before mutations. Keep raw conversations, provider handles and credentials out of Git, workflow reports and feedback. Store credentials in the configured client. Provide local history deletion separately from disconnecting a project.

The service accepts named operations such as start, send message, propose revision, apply revision, stop and accept. Resolve paths and executables from the approved session. Reject arbitrary shell commands, unknown projects, cross-origin requests and expired sessions. Limit agent tools, directory access and spending to the approved launch. Use one authenticated event stream with a sequence cursor and a snapshot on reconnect. Render agent text as untrusted content.

## Dispatch and recovery

- Persist a request ID, normalized intent and expected task version before side effects. Reusing an ID with identical input returns the previous outcome. Reject mismatched input. A deliberate retry creates a new attempt linked to the earlier run.
- Reserve a single writer for the checkout, recheck eligibility and start or resume the workflow. Record the checkpoint before asking the adapter to launch. On a known launch failure keep that checkpoint and offer retry. Never create a second workflow for the same goal.
- A reservation governs workspace clients only. Compare the checkout revision, roadmap and active checkpoints with the preview just before dispatch. If a manual CLI session took ownership or inputs changed, show the conflict and require a fresh preview. Monitor unexpected changes during work and suspend integration until the owner reconciles them.
- A lost reply after launch requires lookup by request or client session ID. Mark an ambiguous run as unknown and hold the writer until reconciled. A timeout alone cannot authorize a replacement. Recover checkpoint, session and pending intents before allowing more work after a restart.
- Closing a tab leaves the local session running. Pausing the queue prevents new starts. Stopping a run requests interruption, waits for confirmation and preserves edits. An unconfirmed stop retains the reservation. On shutdown stop dispatch, settle or explicitly hand off running work and expose unresolved state before disconnect.
- Start with one supported coding client. Require a live two-way exchange in a disposable checkout before calling its adapter ready. Keep a deterministic fake for CI. A client that only supports follow-up turns must advertise that limitation.

## Discussion and changing direction

| User intent | Delivery and effect |
| --- | --- |
| Note | Store locally without calling the agent |
| Ask or clarify | Address the active agent and show queued, sent, acknowledged or failed. Show a reply on the same card. Only claim acknowledgement on a client receipt |
| Answer a blocker | Bind the answer to a specific question. Once resolved, resume the blocked stage and renew assignments |
| Revise requirements | Show old and proposed criteria, affected stages and dependent tasks. Require explicit apply before changing the agreed version |

When live delivery is unavailable, offer a follow-up turn or a confirmed stop and restart. Never present a queued message as read. Deduplicate messages and replies by ID when reconnecting. An answer or suggestion cannot silently trigger a new implementation run.

For example, while CSV export is running, asking “Could we export selected books?” leaves the current brief intact. Applying “Export selected books only and omit personal notes” creates a new version. The coordinator stops or waits for the old writer, reconciles the expected revision, records the approved edit and calls `back` to the earliest affected stage on that route. A feature may return to requirements. A bug that becomes a feature follows the existing reclassification rules. If an edit or transition fails halfway, freeze dispatch and reconcile the saved intent with files and history before retrying.

Retain old messages, runs and checks as history. Reject late delivery from the old run. Recheck affected dependents, suspend stale work, and require fresh verification before acceptance. Match acceptance to the task version, candidate revision and roadmap digest. Repeated acceptance after a lost response reads the recorded delivery outcome.

## Queue and parallelism

**Single writer first.** Preview selected work as ready, waiting for capacity, waiting for prerequisites, needing clarification or ineligible. Report each excluded item. Queue membership is local intent, separate from roadmap priority. Revalidate every claim. Skip blocked items without starving later ready tasks. Hold the writer through review in the single-checkout version. Cancelling a prerequisite leaves its dependents waiting.

**Parallel execution later.** Cap concurrent work and isolate each writer in its own Git worktree with separate checkpoints, ports and test data. Keep the canonical checkout under one integration lead. Reserve a goal once across all worktrees. Conflicting changes to shared files or requirements return to review. Never merge independent full copies of the roadmap.

Treat worker outputs as candidates. Reconcile each change on the current integration base, replay its approved roadmap and specification edits through the lead, and verify the combined candidate before final acceptance. Keep the authoritative workflow history with the lead and label worker evidence by revision. Only the accepted integration result can mark the canonical row Done. Preserve unresolved worktrees for recovery.

## Interface and accessibility

Follow the [monitor guide](../.agents/dashboard/DESIGN.md). Reuse its neutral surfaces, green mark, theme tokens and Base UI controls. Use a selectable list with a task panel, a thread and expandable run details. Keep bulk selection distinct from opening a card. The inbox groups questions, failures and reviews and links back to the relevant event.

Check keyboard selection, focus return, visible labels and text status alongside color. Verify 390 and 1440 px, both themes and reduced motion. Announce meaningful changes without moving focus or replacing a draft. A disconnected view retains the last snapshot, disables unsafe actions and reconciles pending messages before enabling retry.

## Acceptance rehearsal

Run each milestone against an isolated fixture. Create the matching OpenSpec change when implementation of that milestone starts. Keep a separate live pilot with synthetic data and an explicitly connected agent.

| Milestones | Evidence required |
| --- | --- |
| `monitor-opt-in`, `monitor-backlog` | Generate a clean project without the extension. Check CLI and read-only dashboard. Open the optional view, list 40 unstarted rows, reject an unauthorized write, and confirm no runs or file changes |
| `monitor-dispatch`, `monitor-thread` | Start manually between preview and dispatch and confirm the workspace launches nothing. In a fresh case, lose the launch reply, reconnect and find one process. Ask a question mid-run and receive an answer before completion. Exercise an unsupported client and failed delivery |
| `monitor-revise`, `monitor-review` | Change the CSV requirement during work and again at review. Reject old evidence, request rework, verify the current result, accept twice and observe one delivery |
| `monitor-inbox`, `monitor-batch` | With 30 ready, eight dependent and two unclear tasks, start one and leave 29 ready in the queue. Answer a question, pause, restart, cancel and check every task ID |
| `monitor-parallel`, `monitor-pilot` | Repeat with three slots. Expect three running, 27 queued, eight waiting and two needing answers. Inject an integration conflict and verify no premature delivery. Disconnect, remove the extension and resume via the original CLI |

The 40-task counts are test fixtures. Use simulated workers for scale and failure injection. Record actual client capabilities, run count, time, cost and recovery gaps separately for the live exchange.
