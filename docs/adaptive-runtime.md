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

### Measure one Codex exec run

In Bash or Zsh, stream one run directly to the local reducer. Keep pipeline failure handling enabled so a failed client cannot produce a successful measurement.

```sh
set -o pipefail
if usage=$(codex exec --json "Summarize README" | node .agents/scripts/usage.mjs); then
  printf '%s\n' "$usage"
else
  unset usage
  echo "Discarding incomplete measurement" >&2
fi
```

The reducer reads token counts from one final `turn.completed` and rejects token fields in metadata. A reconnect notice can precede completion. A failed turn, multiple completions or malformed JSON invalidate the measurement. To repeat the measurement from a private file outside the project, run `node .agents/scripts/usage.mjs < "$private_jsonl"`. Check the original process exit status separately. Never send the raw stream to a workflow command. If the client separately measured execution and queue times, pass one argument such as `'{"elapsedMs":1200,"waitMs":30}'` to the reducer. Omit unobserved values.

Attach the resulting object as `usage` on the corresponding outcome event or stream row. For example, with a trusted finish event in `event` and successful reducer output in `usage`, run the following from the initiating checkout.

```sh
measured=$(node -e 'console.log(JSON.stringify({...JSON.parse(process.argv[1]), usage: JSON.parse(process.argv[2])}))' "$event" "$usage") &&
  pnpm workflow event ID "$measured"
```

Report each observation once. Retry transmission with the identical event ID and measurements. Use distinct IDs for actual repeated work. Supply only an observed `model` identifier, integer `inputTokens`, `cachedInputTokens` (included in input), `outputTokens`, execution `elapsedMs`, queue `waitMs` and billed `costUsd`. All numbers must be finite and nonnegative. Keep prompts, credentials and transcripts out of IDs, results and metadata. Never infer a model from a recommendation or a charge from pricing estimates.

`pnpm workflow report ID` shows observations and sums across attempts. Missing measurements are unavailable. A partial total covers only the client outcomes that reported that field. Unmeasured launches are excluded. Execution times can overlap and their sum differs from wall-clock stage duration.

### Workspace run measurements

The local Workspace journal records measurements automatically for newly dispatched runs. The task snapshot exposes them as `runs[].usage`. Queue wait covers enqueue to dispatch, and execution time uses the Codex turn duration when provided or local elapsed time from dispatch to the adapter result. A value of `null` marks an unavailable observation. A measured zero stays zero.

The model is the identifier confirmed by the session response. For a fresh thread, Workspace keeps the latest cumulative token snapshot for the active turn. Cached input is already part of input. Resumed threads leave token counts unavailable because the protocol can include usage from earlier turns. Cost is unavailable. Usage measurements contain only compact fields from the protocol and local timing.

## Shared specialist slots

To limit simultaneous specialist assignments in one initiating checkout, set a positive integer while workflow commands are idle.

```sh
mkdir -p .work
printf '2\n' > .work/specialist-limit
```

This local setting covers manual and adaptive workflows. Without it, commands behave as before. It is independent of the planner’s `--max-agents` estimate. Lead assignments are free. Reviewers use ordinary slots and must still meet independence requirements. Waiting never changes a task’s mode or gates.

Use `work` or a client launch event with the intended agent ID before dispatching specialist work. Wait for success before proceeding. The runner coordinates recorded assignments only. A client that reports launches after dispatch must pause those workers itself.

Append `--wait 120` to `work` or `event` to wait up to 120 seconds and retry automatically with locks released between attempts. The maximum is 3600 seconds. Use the same agent, role and note for a retry. Finish or cancel before changing assignments.

When full without a wait, or after timeout, the command exits unsuccessfully with a queue position. Retry the same command or identical event after a short delay. Retry at least once every five minutes to keep the place. Later requests cannot claim an earlier request’s place. If abandoning a queued request, use `pnpm workflow cancel ID AGENT "Withdraw request"`. A queued request records no work or stage evidence. Read a fresh handoff after a stage, attempt or client revision change.

The next admission counts active assignments in saved checkpoints. Finish or cancel a launched worker explicitly, even after a client disconnect. Slow work never expires. A block ends the attempt, so stop workers before blocking. Local SQLite locks release on process exit. After an interrupted command, check handoff and retry the same request. To disable the pool, drain active assignments, withdraw pending requests and remove `.work/specialist-limit` and `.work/specialist-queue.json` while idle.

## Review effects after a wait

When a change separates a decision from its effect, the reviewer must trace who acts, on which resource, under which permission and for which version of the user's intent. Identify each wait, including queueing, retries and asynchronous callbacks. Follow the result through the last wait to the point where it becomes visible, changes stored data or triggers another operation.

Check what can change in the meantime. For a latest-request-wins screen, compare the response with the current request and resource before rendering. For a protected write, the authoritative service must enforce access at the write itself. If revocation can race a separate check, look for an atomic condition, transaction or equivalent guarantee. A client-side check or a request to cancel work cannot establish that a write was prevented. Repeat the reasoning if a guard itself waits.

Use controlled completion gates or barriers to reproduce the order. Record the actual effect log, including intermediate effects that a final value could hide.

| Case | Order to force | Evidence for acceptance |
|---|---|---|
| Stale settings | Start A, start B, finish B, then finish A | Only B is applied. A cannot overwrite B even briefly. |
| Revoked access | Authorize a request, pause it, revoke that actor's access to the resource, then resume | No protected effect occurs. Check the authoritative result as well as the returned status. |
| Passing control | Keep the request current and permission valid, then resume | The expected effect occurs exactly once. Dropping all responses fails this control. |

For retries, distinguish failure before dispatch from a lost acknowledgement after commit. Check the original operation's outcome and count effects across attempts. A retry must respect current access and avoid repeating a committed effect.

Include the ordering, guard location, observed effects and control result in the existing review note. Flag a demonstrated violation separately from missing proof. The lead must obtain missing evidence before accepting an affected path. This is a review responsibility. The workflow records the review and does not infer correctness from keywords.

## Browser evidence

Two attempts at a browser check timed out while clicking a link in a stale tab. A separate probe passed after the tab had synchronized and the link had disappeared, confirming that the completed status persisted after reload. The original check results remained failed.

## Reuse task context

Run `pnpm workflow handoff ID --context` in the initiating checkout. Retain the returned `context.content` and `context.key` together in the current task client. Load the applicable guide excerpts once using the listed paths. On the next handoff run `pnpm workflow handoff ID --context KEY` with that key.

- When `context.reused` is true, reuse the matching local content and excerpts. If the client lost them, request a fresh copy without the key.
- On a miss replace the previous entry. The key covers the task root, goal, route, gates, scope, declared paths and readable inputs, guide fingerprints and up to four validated scoped lessons. The reader skips linked, missing and oversized files. Check these separately when relevant. For content above 16 KiB, `context.omitted` signals a manual read.
- Always read the live stage, assignment, revision, attempt and stale flag. Recheck evidence for the current candidate, load the current contract and role, and share only the recipient's scope. The last result preview is limited to 1,800 characters. During verification peer assignment outcomes are withheld. Keep full history with the lead.

The optional key describes client reuse and grants no authority. Never persist code or decisions with it. Evaluation sessions use the same size limit and retain a single prefix per trial. The coordinator supplies declared source up to 10,500 bytes, refreshes it after candidate changes and sends the same independent check summary to each verifier. Larger files require focused reads. Session records distinguish prefix reuse and completed shell commands from provider-reported cached input.

## QA evidence and targeted recovery

At implementation or verification, run `pnpm workflow focused ID` when eligible. Use `pnpm workflow observe ID "Exact scenario" "Public observation"` for a lead observation. Supply only a short, single-line observation without private paths or decisions. This record grants no approval or manual exception.

Give QA the output of `pnpm workflow handoff ID --qa`. It lists up to 32 proposal scenarios with a check, observation and source. A current passing focused check takes precedence over a lead observation. A gap has a null observation. The omitted count covers overflow and titles unsuitable for sharing. An implementation preview carries into verification on immediate pass of the same revision. Other attempt changes or edits invalidate observations. A failed focused refresh retires prior matches.

From verification or delivery, stop outstanding workers and choose the return that matches the evidence.

- For a missing observation, run `pnpm workflow back ID verify "Reason" --missing "Exact scenario"`. Refresh the evidence on the same candidate.
- For a confirmed defect, run `pnpm workflow back ID implement "Reason" --defect "Exact scenario"`. Fix the candidate before verification.
- Investigate ambiguous results before choosing either return.

Without proposal scenarios, name the affected criterion directly. Both returns preserve history and start a new attempt. Assign an independent reviewer even in Solo, repeat all required verification assignments on the current revision, then run `pnpm workflow verify ID "Evidence" --full`. Delivery requires successful isolated full CI. After further edits or another return, repeat review and verification.
