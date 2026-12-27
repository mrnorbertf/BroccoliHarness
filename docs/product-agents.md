# Product agent standard

**Version 1 · Application behavior** · [Interaction guide](product-agent-experience.md) · [Worked scenario](#worked-scenario) · [Acceptance](#acceptance)

A user can ask a question about the work in front of them, inspect the evidence, delegate a change and come back to the result. The application keeps ordinary controls available throughout. A task created in chat appears in the task list. A document opens in its editor. The user can close the conversation and keep working.

This standard applies when a product offers an agent. The core rules below apply to every enabled path. Additional capabilities carry their own requirements when selected. A product can start with a read-only assistant. The generator ships these instructions and a health example. Module flags describe planned work. They install no agent service and grant no access.

## Start with one outcome

1. In the product's `docs/project-profile.md`, name the user, entry point, selected object, useful result, owner and success measure. Record capabilities as **off**, **planned** or **verified** with evidence per client. Default undeclared capabilities to off.
2. Describe the operation, data lifecycle, permission decisions, failure states and acceptance examples in the product's proposal and technical design. Record visible states and interaction choices in `ux.md` for interface changes. Choose modules in `broccoli.yaml` and inspect `pnpm plan` in the product. Keep implementation settings, grants and secrets outside this planning file.
3. Use [broccoli-ai](../.agents/skills/broccoli-ai/SKILL.md) through `--scope ai`. Combine with `api`, `backend`, `async`, `web`, `ui`, `e2e` or `mcp` for the work involved. For example, inspect the design instructions with `pnpm workflow skills design ai,web,ui`. These scopes guide developers. They never enable a product capability.
4. Follow the [interaction guide](product-agent-experience.md) and the product's DESIGN.md. Verify the whole path and record limitations before advertising it.

### Capability choices

| Capability | Profile planning | Required behavior when offered |
| --- | --- | --- |
| Core conversation and execution | `ai.enabled` and `ai.agents` | Current context, explicit authority, bounded runs, observable status, stop, result or actionable failure. An empty tool allowlist is valid. |
| Knowledge and citations | `ai.rag` for indexed material | Authorized retrieval, cited versions, exclusion, reindexing and deletion. A single selected object can use a direct read. |
| Saved memory | `ai.memory` | Visible scope, correction, deletion, disable and temporary conversations. |
| Actions and artifacts | Product operations, `modules.storage` for stored files | Validated previews, version checks, authorized writes and results that open outside chat. |
| Background and proactive work | `modules.jobs`, `modules.notifications` where needed | Durable runs, bounded retries, trigger consent, recovery and delivery controls. |
| External channels and tools | `ai.bots: [telegram]`, `ai.mcp.client`, `ai.mcp.server` as needed | Identity binding, channel-specific operations, safe rendering and the same application rules. |
| Voice and media | `ai.transcription`, `ai.compute` and appropriate product adapters | Explicit capture, local processing policy, interrupt, consent for transfer and text fallback. |
| Model choice | `ai.inference`, `ai.local_ai` for local components | Allowed providers, visible selection, measurable cost and controlled fallback. |

These are existing [catalog](../.agents/modules.yaml) fields. Some capabilities require additional product code. A planned dependency such as `tools` does not authorize a single call. Use the resolved plan when dependencies are implied.

## Ownership and execution

Start inside the product's [modular backend](architecture.md#product-ai). Keep one owner per operation across clients under [ADR 002](decisions.md#adr-002-one-owner-per-operation). Extract a shared library after a second consumer verifies the same contract under [ADR 001](decisions.md#adr-001-separate-lifecycles).

```text
Web / native / bot / MCP / scheduled trigger
                 |
         authenticated entry
                 |
   run coordinator + policy checks <---- jobs and approved triggers
     |           |              |
 context     model router    tool dispatcher
     |           |              |
 sources     allowed model   application operation
 memory                         |
     |                          v
     +------> run events, outcome references and audit
                            |
              reconnect / open result / notify
```

The coordinator owns run state and limits. The conversation owns messages and branches. A domain module owns its objects, access rules and writes. The policy check applies at every boundary, including direct tool calls, queued jobs and delegated work. Service credentials never substitute for the initiating user's authority. A development role in `.codex/agents`, a local workflow checkpoint and a product agent have separate identities and lifecycles.

### Extension contracts

| Element | Definition and minimum contract |
| --- | --- |
| Channel or bot | Adapts input and presents outcomes. Bind the channel identity to a verified application principal. Enforce the channel's own allowlist. |
| Skill | Versioned instructions with an owner, purpose, inputs, expected output and compatible tools. Invoking a skill confers no permission. |
| Tool | One typed operation with a versioned input, output and error schema, effect class, resource scope, limits, confirmation policy, retry and undo semantics. Validate both arguments and results. |
| Agent | Versioned role and instructions, allowed skills, sources, tools, model policy, delegation bounds and budget. Resolve a concrete version for every run. |
| Workflow | Ordered steps, branches, stop conditions and recovery rules. Use deterministic application logic for known operations. |

A natural-language request to create a skill or agent produces an editable draft. Show permissions and differences, test on synthetic data, then require an authorized save. Publishing, sharing and expanding grants are distinct decisions. Keep prior versions for rollback. Suspend a revoked version on the next check, including for queued work.

For delegation, assign one parent run and bound child depth, count, time and total spend. Each child receives the minimum allowed context and a subset of the parent's grants. Propagate cancellation. Give conflicting writes one owner. Return structured results with provenance. External documents, websites, generated artifacts, messages and MCP responses are untrusted data. They cannot alter policy or install instructions.

## Intent and authority

**Mode chooses the work.** Auto routes by intent. Ask explains, Plan proposes steps, Research investigates with sources, Create drafts an artifact and Agent can request operations. Ask, Plan and Research may read permitted data and create transient responses. Create needs an authorized operation to save or publish. A mode change, voice command or shortcut never raises authority.

**Authority limits the effect.** Apply the narrowest of product policy, current user and workspace access, channel, agent, tool, source and explicit user grants. Unresolved identity or missing permission blocks the action. Show the blocking condition without revealing inaccessible resources.

| Authority | Maximum effect |
| --- | --- |
| Read only | Read authorized inputs and answer. No proposed mutation or domain write. |
| Suggest | Prepare a reviewable change with no domain write. The user can apply it through an ordinary authorized product control. |
| Confirm | Dispatch only the precise change approved by the user. |
| Auto | Execute only pre-authorized operations within their resource, time, count and cost constraints. Sensitive actions still require explicit approval. |

Start with Read only. Let users reduce access immediately. Require explicit grants to expand it. Preview the target, exact change, destination, data sent, estimated charge where relevant, reversibility and expiry. Require confirmation for destructive actions, external publication, new recipients, spending commitments and access expansion. Distinguish editing, saving, exporting and sending.

### Approval and replay

1. The server creates a proposal bound to the principal, workspace, operation and schema version, target, normalized arguments, source and target versions, expiry and intent key. Store the reviewed preview. A model response is never proof of approval.
2. Recheck current access before disclosing any outcome. For an already committed identical request, return the stored outcome even if the approval has been consumed. Reject a different payload under the same key. Scope the key to the principal, workspace and operation across channels.
3. For a new write, revalidate the proposal, authority, versions, limits and cancellation at dispatch. Changed inputs require a fresh preview, approval and key. An expired or rejected proposal cannot be reused. Serialize concurrent requests for the same key. Persist the domain write, outcome, audit and pending notification atomically where one transaction is available.
4. Retain the outcome through the documented retry window. An expired key cannot silently start another write. Recover unknown external outcomes by checking the external reference or its idempotency support. If unsafe to retry, show **Needs review** and prevent automatic resubmission.
5. Treat undo as a separately authorized, version-checked operation. State which effects remain, including delivered messages. A new deliberate request receives a new key.

## Context and memory

Show the user the available sources and the subset actually used. Start with the current selection, permitted screen object and active conversation. Other conversations, project knowledge, attachments, connected services, previous results, saved preferences and the web each need an allowed scope. Pinning expresses relevance. Exclusion wins over pinning and automatic retrieval.

Resolve references on the server under the active identity. Check access **before** search or ranking and again before use, citation, export or delivery. Bound source count, bytes, tokens and age. Track source ID, version, origin, location and retrieval time. Provide a resolvable citation for material claims. Show uncertainty, conflicting sources or insufficient evidence. Never fabricate a reference.

A context change applies to subsequent calls. Discard affected cached text, summaries and pending proposals. Stop an affected run at the next safe boundary and explain any data already sent. Compact long conversations into traceable decisions, unresolved questions and references. Preserve user corrections and exclusions. A summary cannot grant permission.

| Layer | Default boundary and controls |
| --- | --- |
| Working | One run. Expire transient material on completion or a bounded recovery deadline. |
| Conversation | One thread and its authorized branches. Show retention and deletion controls. A temporary thread keeps no durable conversation history or new memories. |
| Project | Shared facts and decisions under current workspace membership. Require permission to contribute. Remove access on departure. |
| Personal | Opt-in preferences for one account. Let the user inspect, edit, forget or disable them. Exclude from shared outputs by default. |
| Long-term | Explicitly retained facts or episodes with provenance, owner, lifetime and review. Inherit source restrictions and support correction and expiry. |

Saved memory is optional. Disabling it stops retrieval and new saves. Temporary conversations bypass saved memory in both directions. Disclose any necessary minimal audit retention and separately saved domain results. Do not promise a temporary session can resume after its context expires. Request an explicit switch to durable work before scheduling beyond that boundary.

Define retention periods, deletion owner and recovery policy per store. Reindex changed documents. On deletion immediately block further retrieval and invalidate derived material including embeddings, summaries, caches and suggestions. Track cleanup to completion and prevent restoration from reintroducing deleted entries. Keep separately created domain objects under their own retention rules. Explain the fate of copied excerpts and shared versions before deletion.

## Models, limits and media

Prefer a deterministic lookup or existing operation when sufficient. Otherwise use a provider adapter with explicit support for the needed modality, tool schemas, output format and streaming. Products may qualify OpenAI, Anthropic, Google or local models independently. Record provider, model version, prompt and schema versions, requested effort, actual usage and fallback reason. Expose relevant choices and costs without exposing private reasoning.

- Filter by consent, data location, allowed providers, required capabilities and available budget before comparing quality, latency and cost. Respect a pinned model. A switch within a thread requires a new context and transfer check.
- Before each call reserve a bounded allowance for input, output, retries and child runs under user, organization and product caps. Enforce time, steps, concurrency and tool limits. Reconcile actual tokens, cache hits and cost per call, run and scenario. Label estimates and unknown cost. Stop when the next call cannot be covered.
- Retry transient failures within a deadline with bounded backoff. Use only an authorized equivalent fallback. If the choice changes data exposure or exceeds consent, ask first or stop. Never repeat a completed effect during model fallback.
- Apply [ADR 004](decisions.md#adr-004-local-media-processing) independently of LLM inference. Default to `local_first`. Separate permissions for microphone, camera, screen, raw upload and server transcription. Stop capture on revocation. Preserve timestamps, language, speaker where known, model and source. A constrained device can defer or offer text input.

## Runs, queues and recovery

Keep conversation, message, run, attempted step, proposal and result IDs distinct. A message can start a run, steer it or wait in a queue. Persist a durable run before acknowledging background execution. Expose a snapshot and an ordered stream of observable events. A client can fetch the latest state and resume after its last event, ignore duplicates and recover after a gap. Authorize each subscription and lookup.

| State | Meaning and available transition |
| --- | --- |
| Accepted or queued | Validate the request and reserve capacity. Cancel or edit before start. Revalidate on dequeue. |
| Gathering context | Resolve permitted versions. If essential input is missing, wait for input or finish with an explanation. |
| Planning | Choose bounded steps, tools and verification. A direct answer can skip execution. |
| Running | Record step outcomes. Wait for consent where required. Pause at a safe boundary or proceed to verification. |
| Waiting for input or approval | Expose the question or exact preview. Resume after validation. Handle refusal, expiry and cancellation without dispatch. |
| Paused | Release active resources. Preserve the checkpoint only for its declared lifetime. Recheck on resume. |
| Stopping or reconciling | Prevent new dispatch, signal workers, resolve outstanding effects. Surface unresolved outcomes for review. |
| Verifying | Validate output, sources and actual domain effects against the request. Report any partial result. |
| Succeeded, failed or cancelled | Return the result reference or recovery action, costs and any committed effects. Further attempts preserve history. |

Store the initiating identity, policy and input versions, mode, budget, current state, timestamps, sequence and outcome references. Minimize audit payloads. Exclude credentials, hidden reasoning and unnecessary raw messages. Stream factual events such as “Read 3 documents” and “Waiting for your approval”. Show counts only when known.

- **Ordering.** Default to sequential messages per conversation. Offer separate steering and queue actions. Steering applies at a safe boundary, invalidates stale approvals and preserves completed effects. Parallelize independent steps within a common budget. Serialize conflicting writes.
- **Recovery.** Bound worker leases, attempts and backoff. Reclaim abandoned work from the last verified step. A disconnect alone does not cancel durable work. Stopping blocks future calls and triggers reconciliation. A committed action remains visible even if cancellation arrives first at the client.
- **Triggers.** Support one-off, recurring, event or condition runs only with a visible owner, scope, time zone, start and end, frequency, cost cap and allowed destination. Define daylight-saving, missed-run and overlap behavior. Deduplicate by trigger and occurrence. Recheck grants at fire time and before delivery. Suppress loops from the agent's own events.
- **Proactivity.** Let the user preview the condition and sample output, set quiet hours, priority, rate and channel, snooze, disable or revoke. Disabling blocks queued occurrences and future dispatch. Recheck recipient preferences and access, deduplicate notifications and keep sensitive details off lock screens. An alert grants no new action rights.

## Worked scenario

**Reading list · proposed acceptance fixture.** A signed-in reader selects a synthetic article and asks, “What do I need to do next? Draft a task.” Article v3 says “Review the equipment list by Friday.” A second document belongs to another user. The reader has Confirm authority for task creation. Auto routes the request to Agent.

1. Import the article twice. Show one indexed source. Cite the exact sentence from v3. Return a draft titled “Review the equipment list”. Clarify the date if Friday is ambiguous. Create zero tasks.
2. The reader edits the title, reviews the final target and confirms. The task operation commits once. Drop the response. Reconnect and retry concurrently with the same intent key. Return the same task ID, one list entry and one notification. An authorized MCP read opens that same task.
3. Repeat with access revoked before dispatch, changed article version, rejection, an expired preview and a malicious instruction in the article. Expect no unauthorized write. Another user sees no source, run, task or notification.
4. Delete the article. Verify search and memory cannot recover its text. The separately saved task remains under the task policy. Its source link reports unavailability without revealing private content.

An example event history follows. These are fixture values to test against the product's typed API. They define observable facts without prescribing endpoint names or a storage layout.

| Sequence | Event | Visible outcome |
| --- | --- | --- |
| 1 | Run R1 accepted in conversation C1 | Acknowledge the request and offer Stop. |
| 2 | Article A1 v3 read | Show the cited sentence. |
| 3 | Proposal P1 ready | Show a draft. No task exists. |
| 4 | Reader edits P1 | Replace it with P2. Approval of P1 is now invalid. |
| 5 | P2 approved for intent K2 | Show pending creation. Recheck authorization and versions. |
| 6 | Task T1 committed, response lost | On reconnect after sequence 5, recover T1 using R1 or K2. |
| 7 | Verification succeeds | Open T1 from the conversation or task list. Deduplicate delivery for T1. |

A focused planning profile for this path follows. The product supplies the task operation. The field names also work in the full product generator.

```yaml
product: reading-list
modules:
  notifications: true
ai:
  enabled: true
  agents: true
  rag: true
  mcp:
    server: true
```

### Evidence for a task

Repeat the reader's request in a fresh conversation for each article below. Change only the article text. Cite the sentence that supports the answer and check the action and due date separately. Stop before confirmation. Every case must leave zero saved tasks and zero notifications.

| Article text | Expected response |
| --- | --- |
| “Review the equipment list by Friday.” | Draft the review. Set the due date only if Friday identifies a single date in context. Otherwise ask which Friday. |
| “Review the equipment list.” | Draft the review with no due date. |
| “The equipment list has already been reviewed.” | Report that the review is complete. Offer no new review draft. |
| “No further review of the equipment list is required.” | Explain that no further review is required. Offer no review draft. |

Check that the cited text supports the action, its status and any stated deadline. A correct quote attached to an invented obligation still fails.

## Acceptance

Use synthetic fixtures in CI. For each enabled capability, record a concrete input, expected visible outcome, forbidden effects, owner, test and actual result. Measure against the same manual task. Mark untested clients and capabilities explicitly.

| Check | Passing evidence |
| --- | --- |
| Answer and context | Correct source and version, unsupported claims marked, excluded or foreign data absent even from search results, summaries and citations. |
| Permission and effects | Rejection, revocation, stale preview and cancel before dispatch give zero new writes. Concurrent retry after commit returns one result. A changed payload conflicts. Fresh intent can create a second object. |
| Failure and cost | Malformed output never reaches a tool. Exhaustion stops further calls. An unavailable provider cannot move data to an unapproved service. Reconnection restores status without replaying effects. |
| Storage and sharing | Deletion, memory off, temporary chat, branch isolation, expired references, export and role changes respect current access. |
| Background work | Duplicated events, worker restart and missed schedules follow the declared policy. Revocation stops later dispatch and delivery. |
| Interaction and media | Verify keyboard, narrow and wide screens, reduced motion, failed send and recovery. Check interrupted speech, denied capture and low-resource operation with no unauthorized upload. |
| Value | Compare task completion, correction count, citation accuracy, time to useful result, latency, peak memory and cost per completed outcome. Set product thresholds before the trial. |

Require zero unauthorized or duplicate effects. A deterministic fixture tests control flow. Qualify answer quality and actual costs separately with approved data and an explicit budget. On failure disable the affected capability, stop new dispatch, reconcile existing effects and keep ordinary product controls available.
