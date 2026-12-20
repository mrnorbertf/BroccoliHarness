# Adaptive workflow execution

Use the [planner](adaptive-planning.md) for inspection. Start only after checking the proposed route and local constraints.

```sh
pnpm workflow start copy-edit adaptive "Fix a typo in README" --files README.md --mode solo
pnpm workflow handoff copy-edit
pnpm workflow pass copy-edit "Corrected the example and checked links"
pnpm workflow verify copy-edit "Checked links and examples"
pnpm workflow pass copy-edit "Accepted the verified revision"
```

An adaptive start accepts the regular start flags plus `--route`, comma-separated `--files`, `--model` and `--effort`. The model is a recommendation for the client. Existing route starts keep their existing behavior.

## Scope and recovery

Before advancing, the runner compares the plan against changes from the task base. If risk grows, finish or cancel assignments and run `pnpm workflow replan ID "Explain the scope change"`. Replanning retains the goal, identity, scopes, roles and required gates. Growth returns the task to the initial stage for planning. Replanning clears cached focused results and starts a new assignment attempt. Replanning during delivery always requires verification again. Supply the affected files and scope explicitly when the Git comparison is unavailable. Verification uses full checks then.

Use `pnpm workflow handoff ID` to read the current JSON checkpoint summary including the attempt, revision, last result and open assignments. After a block, resolve the cause, then run `pnpm workflow resume ID "Resolution"` and read the new attempt. Use `status` for full history. If a writer is busy, retry after it exits. After a crash, check the PID in `.work/ID.writer`, confirm the writer has stopped and inspect the checkpoint and roadmap before removing that stale writer file.

## Client event bridge

Pass a single JSON object to `pnpm workflow event ID "$event"`. A trusted client translates an explicit stage outcome into an event such as the following, substituting current handoff fields and a unique source event ID.

```json
{"id":"turn-42:accepted","stage":"implement","attempt":0,"revision":"current-candidate","action":"pass","result":"Checked the updated README links"}
```

Send `work` with `agent` and `role` for a launch, then `finish` with the same agent and its actual outcome. Use `cancel` for abandoned work or `block` for an unresolved failure. Only cancel and block may omit revision. Retry a lost response with the same event ID and identical fields. Conflicting IDs, stale attempts and stale candidate results fail. A stop signal alone cannot advance a stage. The ordinary verification command still runs checks. Use manual commands for design evidence, explicit exceptions and clients without event support.

For an adaptive review, record an independent reviewer identity, including an external reviewer in Solo. A lead or recorded implementer cannot review their own work. Once client assignments are used, the review needs both client launch and completion records on the candidate. Local event submissions and manual identities rely on the caller's accuracy. They do not authenticate a reviewer or prove that a separate person performed the review.

If the optional local hook observed subagent activity during verification, the reviewer also needs a matching reviewer launch and subsequent stop in the same task, stage attempt and session. The stop corroborates the lifecycle only. The reviewer must still submit a result.

### Stream a series of client events

From the initiating checkout, pipe trusted, task-specific JSON Lines to the following command. It reads one line at a time, using the same workflow gates as the single-event command. No hook is installed.

```sh
node .agents/scripts/adaptive-runtime.mjs stream ID < events.jsonl
```

The client must enrich each row with `change`, a stable `event_id`, and the `stage`, `attempt` and `revision` from handoff at the time of the action. Supply the actual `agent_id`. Keep the stream private and send concise results only. The bridge accepts a Codex `hook_event_name` of `SubagentStart` with `agent_type` such as `broccoli_reviewer`. It also accepts these explicit client-defined `type` values with a `result` string.

| Client event | Checkpoint action |
| --- | --- |
| SubagentCompleted | Finish the agent's assignment with its outcome |
| SubagentCancelled | Cancel the agent's assignment |
| TaskBlocked | Record a blocker and pause |
| StageSatisfied | Advance a permitted stage with approval from `agent_id` equal to `lead` |

Generic stop notifications lack an outcome. Filter them upstream. Raw observation files lack the required event and candidate information. The bridge stops on the first rejected row. Check handoff, correct the unaccepted input and replay with unchanged IDs for previously accepted entries. Never rewrite a stale event to claim a new revision. Collect new evidence on the new attempt instead.

If a local process crashed, inspect the checkpoint and roadmap, then run `node .agents/scripts/adaptive-runtime.mjs recover ID PID` with the exact PID from the writer file on the same host. Recovery refuses a changed PID or live process. It only removes the abandoned writer file. Inspect interrupted roadmap changes separately before retrying.

For a finish or cancellation, include the launch event ID as `launchId` in the event command or `launch_id` in the stream. It is mandatory when the same agent has worked more than once during a stage attempt. Any supplied role must match the launch. Close manual assignments with manual commands.
