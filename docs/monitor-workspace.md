# Optional agent workspace

Use one local window to choose goals from a Broccoli roadmap, start Codex, discuss changes and accept a verified result. The [task monitor](harness.md#task-monitor) continues to serve read-only views. Generated projects, their dependencies, application builds and deployment profiles are unchanged.

## Start a session

Use the [harness prerequisites](../README.md) and a trusted Git checkout with an initial commit, an installed Broccoli runner and an ignored `.work/` directory. Run these commands in **BroccoliHarness**.

```sh
pnpm install --frozen-lockfile
pnpm workspace /absolute/path/to/project
```

The command builds a separate UI, binds to 127.0.0.1 and prints a private URL. Supply a port as a second argument if needed. Open the complete URL locally and keep it private. Opening the page launches no agent. The service recognizes Broccoli 0.3.1, 0.4.x, 0.5.x, 0.6.x, 0.7.x and 0.8.x with a legacy runner and 0.9.x and 0.10.x with the native runner. Other versions are view-only. The Rust server uses the selected checkout’s workflow launcher and preserves the existing SQLite journal. Use the repository's normal setup and ownership rules before starting a writer.

Agent runs need a signed-in local Codex client with app-server support. The launcher uses the absolute `CODEX_APP_RUNTIME_CLI_PATH` when present, otherwise `codex` on PATH. Set `BROCCOLI_CODEX_MODEL` to an available model if the client's default is unavailable. The provider may process project content and charge for use. Each attempt has a 30-minute timer. Billing limits and usage reporting belong to the provider.

## From backlog to acceptance

1. Search with **/**. Select individual goals or **Select available**, then preview the selection. Free Now and Next items are eligible. Prerequisites wait for delivery. Later and Ideas require an owner decision in the roadmap. Manual tasks remain under CLI control. An active manual workflow restricts new launches in that checkout to read-only inspection.
2. Review the checkout, tasks, route, queue counts and access. Choose **Includes web UI** for interface changes. Start different routes or scopes in separate selections. **Read-only inspection** runs a planning turn without starting a workflow. A writer starts the project's workflow in Solo mode.
3. In **Discussion**, save a private note, send a question to the active turn or answer a blocker. A sent status means the client accepted the input. Look for a reply before assuming the agent acted on it. When delivery fails, the thread records the failure. **Inbox** collects questions, stopped attempts, failures and pending decisions.
4. **Revise brief** previews the new criterion, affected stage and direct dependents. Applying it interrupts the attempt, revisits the workflow, updates the roadmap text and invalidates earlier evidence. The lead updates the applicable proposal and revisits dependent design and UX decisions. The new brief is visible in Git. A chat message alone leaves the criterion intact.
5. Inspect the diff and actual checkout. Large previews are truncated. For an isolated worker, confirm integration first. **Verify** runs the selected project's checks with local permissions outside the agent sandbox. Review the report. Request another revision or accept the verified version. The project workflow performs delivery and unlocks dependents. Publishing is a separate action.

## Follow a task in Pipeline

Open **Pipeline** to follow agent work through integration, verification and review. Tasks stay in the list when the agent stops writing. Work accepted here moves to **Completed**. The active step and next action appear above the discussion. Expand **Changes** for the diff and checkout path.

- **Waiting to integrate** means another task holds the destination. Open that task to see its status. Your candidate stays in its separate folder until you confirm integration.
- **Ready to verify** means the local changes still need checks. With one writer the agent works in the destination directly and skips the integration step.
- **Verification failed** keeps the candidate in place. Expand **Check output** for the log. **Resume agent** starts another attempt with the existing edits. Send the agent details of the fix in Discussion. **Retry checks** reruns verification on the same candidate. After edits, obtain a fresh candidate before verification.
- **Ready for review** means checks passed. Review the report and diff before accepting. Acceptance leaves Git publication to the owner.

## Queue and parallelism

The default limit is one. A writer keeps its place through verification and review. **Pause queue** prevents further starts. It leaves current work running. Stopping an attempt preserves edits. Answering a question resumes the same task ahead of new work.

Choose two to five slots before queuing work on a clean base. Each writer uses a detached Git worktree under the private workspace directory. The service copies runner dependencies and includes accepted working-tree edits in the next worker's base. Product dependencies, shared services, ports and project-specific integration locks remain the project's responsibility. Use one slot or the project’s own integration process if those resources cannot be isolated.

Integration checks the current base, applies one patch at a time, imports the worker checkpoint and requires fresh verification on the combined checkout. Conflicts retain the worker for inspection. Review the actual files before recovering a partially applied change. Keep the selected checkout exclusive to this session. Workspace reservations do not coordinate independent CLI processes or other checkouts.

## Components and recovery

| Component | Responsibility |
| --- | --- |
| [UI](../workspace/src/workspace.jsx) | Monitor design tokens, accessible list and task detail, authenticated snapshots, reconnect and pending request retry |
| [HTTP server](../.agents/cli/src/workspace/server.rs) | One trusted root, session token, host and origin checks, static assets and named JSON actions |
| [Project reader](../.agents/cli/src/workspace/project.rs) | Roadmap order and dependencies, checkpoint history, Git fingerprints, project workflow commands and candidate patches |
| [Coordinator](../.agents/cli/src/workspace/service.rs) | Queue, ownership, versions, attempts, discussion, verification and acceptance |
| [Codex adapter](../.agents/cli/src/workspace/codex.rs) | Separate app-server per attempt, read-only or workspace-write sandbox, live steering, replies and interruption |
| [Journal](../.agents/cli/src/workspace/journal.rs) | Private SQLite state, exclusive session lock, request IDs and outcomes scoped to the checkout and Git repository |

The browser removes the token from the URL and uses session storage. Closing a tab keeps the service running. Reopen the terminal URL to reconnect. The UI polls for snapshots. A repeated request ID returns its earlier outcome. An uncertain action requires inspection. A deliberate retry starts another attempt.

Stop the service with Ctrl+C. After a restart the queue stays paused if work was queued. **Needs check** holds ambiguous attempts until the owner checks the previous process and files and confirms it stopped. For manual handoff, stop the agent, withdraw the reservation, open the recorded checkout and use the project's normal `workflow status ID` command. Existing files and checkpoints stay in place.

History and retained worker trees live under `~/.broccoli/workspaces/<checkout-hash>/`. Treat that directory as private. Before deleting local history, stop the service, inspect `git worktree list`, preserve needed edits and retire the corresponding workers with Git. Removing the journal loses discussion and replay protection. The standalone CLI uses the project files independently.

## Workflow planning

Workspace uses the same read-only planner as the workflow CLI and passes the selected route, relevant guidance paths and gate requirements to the agent. It honors the owner's route and uses the installed named route for older projects. Source excerpts stay out of the launch prompt.

The current Codex adapter supports one agent per task. Workspace launches in Solo and preserves required review gates. Read-only planning stays read-only, and the owner still authorizes verification and acceptance. Model recommendations are advisory when the adapter has no runtime catalog. Codex uses its default model or the locally configured `BROCCOLI_CODEX_MODEL`.

Workspace declines a revision that adds risk, scopes, roles or gates beyond the current checkpoint. Withdraw the task and continue in the project CLI with a workflow that covers the revised brief.

When independent review is required, use a separate reviewer to record review on the candidate revision at the verify stage, then authorize verification. For a detached worker, integrate and inspect its changes before recording review on the resulting candidate. If an older runner cannot record independent review, upgrade it or use a manual workflow with a separate reviewer.

## Acceptance rehearsal

The [roadmap](../ROADMAP.md) groups the original ten milestones into the single integrated change `monitor-opt-in`. Run `pnpm workspace:test` for the Rust backend suite. Full `pnpm check:ci` also builds the client and tests Workspace and the standalone dashboard with the generated project’s pinned Chromium runtime.

| Original milestones | Evidence |
| --- | --- |
| `monitor-opt-in`, `monitor-backlog` | Private session, stale and unauthorized requests, manual ownership, roadmap selection and dependency display |
| `monitor-dispatch`, `monitor-thread` | Request replay, interrupted starts, live steering, failed delivery, sandbox mismatch and cancellation |
| `monitor-revise`, `monitor-review` | Mid-run and post-check revisions, stale acceptance rejection, repeated acceptance and dependency release |
| `monitor-inbox`, `monitor-batch` | Questions and answers, paused queue, stop and restart, owner recovery, keyboard and reconnect checks |
| `monitor-parallel`, `monitor-pilot` | 40 simulated tasks with three isolated runs, 27 queued, eight dependent and two awaiting answers. Conflicting edits stop integration. Live trials are described below. |

**Live pilot, 2026-12-20.** A project running Broccoli 0.4.0 received a mid-run question in a read-only Codex turn. The browser showed the existing roadmap and protected ongoing CLI work. Product changes continued through the project's own integration process.

A separate disposable checkout exercised a writable Codex turn, review, retry after a lockfile change, verification and acceptance. The live trials used one agent at a time. The 40-task counts use controlled workers. Provider cost was unavailable.
