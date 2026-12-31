# Stage cards and context reconstruction

**BroccoliHarness 0.10.0.** The local Codex runner is an explicit execution option. This guide separates executable behavior from future work.

## Run from the project root

Use a trusted Git checkout with a local branch, current committed instructions, ignored .work directory, installed dependencies and a signed-in Codex CLI. Review the selected scope and existing changes. Task trees start at HEAD. The runner does not copy uncommitted edits or install dependencies in the new tree. For a build that needs local dependencies, prepare the tree after a manual start. Isolated verification installs dependencies separately.

For a new task, the lead records the roadmap goal where applicable and runs the following once. This launches real model calls and can incur charges. Use Node directly to keep the commands identical on pnpm and [npm](npm-adoption.md).

```sh
node .agents/scripts/workflow.mjs run homepage "Build the homepage" --scope web,ui --strategy double
```

For checkpoint inspection without launching workers, start manually instead in a separate task.

```sh
node .agents/scripts/workflow.mjs start preview-home adaptive "Build the homepage" --scope web,ui
node .agents/scripts/workflow.mjs card preview-home
```

A UI task needs the proposal, design and UX document. The lead can run `pnpm artifacts init preview-home --ui` once in the task tree after starting manually, then save the agreed drafts as stages progress. Graphify validates the proposal at requirements and the completed links at design. See [linked artifacts](artifacts.md).

Continue an active task with `node .agents/scripts/workflow.mjs run ID`. Keep the initiating checkout for commands. Inside the registered tree workers can read project instructions, source and their packet. The CLI blocks recursive workflow writes from marked workers. This guard prevents mistakes. Use a separate security sandbox when needed. Run only trusted projects. Research uses the initiating checkout read-only. Work requiring approval must stop for the existing approval process.

| Control | Effect |
| --- | --- |
| `--strategy auto` | Select the highest positive eligible weight from .agents/strategies.json. Route and risk override risk alone. Insertion order breaks ties. Initial weights express preferences, not measured success rates. |
| `--strategy solo` | Preserve one logical executor, changing the session at each selected stage. Mandatory reviewers remain required. |
| `--strategy double` | Use the Solo checkpoint with an independent reviewer at verify. The reviewer sees the candidate, acceptance criteria and verification contract. Product checks still run separately. |
| `--strategy team` | Record stage owners and supplemental assignments. Run sequentially. For genuine parallel work coordinate independent trees and integrate before verification. |
| Plain | External baseline with ordinary product instructions and no Broccoli runner. No strategy can silently bypass a mandatory gate. |
| `--files a,b --scope web,ui --model MODEL` | Optional start inputs for planning and execution. Defaults to the client's model when unspecified. |
| `--probes 2 --choose` | Generate two or three read-only proposals per selected requirements and design stage. Without choose the stage owner composes them. With choose, continue with run ID --pick 1 or another displayed number. |
| `--budget 8` | Bound launches per invocation, including probes. Default 16, maximum 64. One worker has a 15 minute timeout. No automatic repeat after budget exhaustion. |

## Storage and recovery

The checkpoint is .work/ID.yaml. Under .work/cards/ID the task file pins the selected policy, the runner file holds the active PID, attempt files store worker intent, alternatives, results and observed usage, and numbered files are accepted only when their digest matches the checkpoint transition. Store no secrets in summaries. Keep these records private. Use `workflow reflect ID` to rebuild reflection.json. Compare actual returns, failures and measured cost for similar tasks. A workflow delivery is separate from product acceptance. Missing usage remains unknown.

A demo or blocker pauses the workflow. Review the reported files and omissions. Continue with `workflow run ID --feedback "Keep the layout and revise the primary action"`. The correction and previous blocker travel with the next attempt. When the contract changes, use the existing back command to return to the owning stage. Replan explicitly when scope grows. A failed verification requires correction and fresh evidence. See [runtime recovery](adaptive-runtime.md).

If the process dies, check the PID and any surviving worker before removing a stale runner file. A pending intent without confirmed completion blocks automatic replay. Inspect its agent ID, result, checkpoint and actual diff. Cancel only a stopped open assignment. Record the incident with block, then resume after reconciliation to create a fresh attempt. Never delete task edits to force a retry. If the checkpoint advanced already, continue from its current stage. A completed worker can be reused within its attempt only on the same candidate.

## Evolving the workflow

Use the reflection alongside held-out acceptance and the original alternatives. Propose a versioned change to the matching strategy weights or the ordered stages in .agents/workflows. For example, support a separate plan by inserting it after design, adding its stage contract with a registered owner, and registering those inputs in the template. The standard keeps required milestones in order. Review the evidence, run workflow check and tests, increment the strategy version, then commit the reviewed policy. Drain existing runs before changing route definitions. Revert the policy and route together to roll back. Automatic policy mutation, cross-client adapters, server-managed background execution and provider-controlled compaction are outside this release.

## Why preserve stage boundaries?

A user asks for a homepage once. Every subsequent participant needs the same goal and accepted decisions. Replaying a long conversation can bury those decisions under abandoned alternatives, logs, and coordination messages. An arbitrary summary can lose a requirement. A new session can also cost more than continuing a short one.

Broccoli already uses [selective context through ICM](harness.md), [adaptive routing](adaptive-planning.md), and [checkpoints and context reuse](adaptive-runtime.md#reuse-task-context). In manual operation the lead controls transitions and the client launches agents. A handoff key lets a client reuse matching content. It cannot remove conversation history. The runner makes each transition reproducible from durable inputs and launches the next execution where the client permits it.

## What a card carries

A **task card** preserves the original request, accepted clarifications, constraints, acceptance criteria, project revision, and selected workflow version. Append owner corrections with their source. Keep earlier revisions available so a reviewer can trace why a decision changed.

A **stage card** describes one unit of work. The workflow defines its contract. Each attempt records a separate result.

| Field group | Contents |
| --- | --- |
| Identity | Task and stage IDs, attempt, checkpoint revision, execution role |
| Inputs | Required artifact references and fingerprints, applicable task criteria, unresolved questions |
| Authority | Worktree, permitted reads and writes, required approvals, execution budget |
| Guidance | Stage instructions, selected skills, relevant project rules and source locations |
| Outputs | Expected artifacts, decision rationale, known omissions, evidence for each exit criterion |
| Outcome | Accepted, returned for correction, or blocked, with reason and next permitted action |

A card can reference [linked change documents](artifacts.md), code, tests and reports. The proposal owns scenarios. The design owns technical decisions. The UX document owns visual and interaction decisions for UI work. A small change may need only a checkpoint entry and a test result. Avoid copying documents into every card.

```mermaid
flowchart LR
    T[Task card] --> B[Context Builder]
    W[Selected stage contract] --> B
    A[Accepted artifacts] --> B
    B --> E[Executor Adapter]
    E --> R[Stage result]
    R --> G{Gate}
    G -->|Accept| A
    G -->|Correct| B
    G -->|Missing decision| H[Pause affected work]
    G -->|Final acceptance| D[Delivery]
```

## Walkthrough · Build the homepage

The planner selects only necessary steps, preserving mandatory checks. This example assumes a keyboard-accessible primary action linking to registration. That choice would need grounding in the product brief. The existing [feature route](../.agents/workflows/feature.yaml) can keep planning within design. A separate planning card below illustrates an optional split.

| Stage | Selected input | Durable output and exit check |
| --- | --- | --- |
| Discover and specify | Request, existing routes, audience, analysis guidance | `proposal.md` explains the user need, choice of destination and observable registration outcome |
| Design | Accepted requirements, design system, accessibility guidance | `design.md` links to the proposal and specifies the route and dependencies. `ux.md` links to both and describes layout, focus and responsive states |
| Plan | Requirements, design and planning skills | A plan in the technical design maps scenarios to implementation steps and checks |
| Implement | Plan, applicable design excerpts, UI skills, relevant source | Candidate changes and focused test results identify the exact revision tested |
| Verify | Original criteria, integrated candidate, verification guidance | Recorded keyboard, navigation, viewport, accessibility and required CI results |
| Deliver | Accepted candidate and evidence | User receives the outcome, limitations, and location of the work |

For example, the planner receives the decision to link to registration and its acceptance scenario. It does not need the exploratory transcript. The verifier still receives the original requirement even if the implementation summary omits it.

## When context changes

- **At a selected stage boundary**, reconstruct from the task card, current contract, accepted dependencies, and applicable skills. Include earlier artifacts only when required. Recheck live authority and revision.
- **Within a stage**, continue the session. For long debugging runs, compact disposable history while preserving failed hypotheses and pending checks in the card. Use fresh reconstruction if the client loses state.
- **For coordination**, keep a small index of decisions, open assignments, and checkpoint references. A lead can retain a short summary and reload authoritative state on demand.

A missing dependency blocks dispatch. Changed requirements invalidate affected downstream evidence. If keyboard navigation fails, return the failing scenario and reproduction to implementation. Recheck the new candidate before accepting it. After an interrupted write, inspect the checkpoint and worktree before retrying. Reject duplicate or stale completions.

## Codex Desktop walkthrough

**Foreground execution.** A user asks in Desktop to build the homepage. The Desktop agent records the request, corrections, scope, acceptance criteria and unresolved choices. It starts one local Broccoli runner under existing permissions and waits for its result. The runner is a deterministic process. It owns scheduling and, under the lead's authority, is the sole checkpoint writer. The Desktop agent cannot also advance stages. The existing start command still only prepares a checkpoint. The run command owns the loop.

```mermaid
sequenceDiagram
    participant U as User
    participant D as Desktop
    participant R as Broccoli runner
    participant C as Codex CLI
    U->>D: Build the homepage
    D->>R: Start once with goal and worktree
    loop Each selected stage
        R->>R: Build packet from accepted inputs
        R->>C: Fresh exec in task worktree
        C-->>R: Result, artifact references, evidence
        R->>R: Check candidate and record decision
    end
    R-->>D: Outcome or actionable blocker
    D-->>U: Preview, limits and verification
```

### Session boundary

The adapter starts a new [non-interactive Codex invocation](https://developers.openai.com/codex/noninteractive/) per selected stage. No resume, fork or new sidebar chat is required. The user keeps the original conversation. Stage workers do not inherit that conversation. Project instructions, configured tools, memory and accessible files may still supply additional context. A smaller prompt alone gives no access isolation. If a blind check requires hidden evidence, use a separate restricted workspace.

An illustrative invocation for a read-only planning stage follows. The runner supplies the packet on standard input and captures the final structured reply in a private attempt directory. The adapter uses private temporary files and consumes event lines in memory.

```sh
codex exec --ephemeral --sandbox read-only --json \
  --output-schema "$schema" -o "$attempt/result.json" - \
  < "$attempt/packet.md" > "$attempt/events.jsonl"
```

The runner sets the working directory to the task worktree. Read-only probes return proposals in their summaries. Only the discovery lead and implementation owner on product routes are eligible to write in the task tree. A read-only role always wins. The analyst and architect return drafts in their cards. The lead saves approved documents in the task tree and validates their links with Graphify. If a read-only worker needs a missing decision, return a blocker. Reconcile changed inputs at the owning stage before continuing. Preserve the approved proposal during design and the linked documents during implementation. Implementation requires scoped write access. Never broaden permissions to get past a blocked step. Ephemeral mode controls session persistence. Starting a fresh invocation supplies the history boundary. A valid JSON response still needs artifact checks and actual acceptance evidence.

The worker entry instructions must explicitly recognize an existing assignment so a worker does not start another planner or runner. Keep project policies intact. A worker cannot delegate recursively, change the route, approve itself or write workflow state. Enforce sensitive boundaries with permissions and independent validation. Record actual executor settings, stage duration and usage when available.

### Who keeps it running?

The runner lives for the foreground command. Closing Desktop or interrupting its command can stop progress. Persist the attempt before launch and the validated result before advancing. After interruption, inspect the checkpoint, live processes, worktree and recorded result before retrying. Recover a completed attempt once. Do not replay an uncertain write. A user correction invalidates affected downstream work and must reach the runner through an explicit control channel or a pause and restart. A running CLI process cannot infer edits to the Desktop conversation.

Routine transitions need no user action. A missing permission, consequential unresolved choice or requested prototype review pauses dependent work. A separately managed local service would be needed for reliable operation independent of Desktop. If interactive control becomes necessary, a client can use the [Codex App Server](https://developers.openai.com/codex/app-server/), initialize the connection, call `thread/start` for each stage, send `turn/start`, handle permission requests and inspect the status on `turn/completed`. This still requires a scheduler and does not promise sidebar synchronization.

### First implementation test

Run two read-only stages on a fixed homepage brief. Put a synthetic unrelated marker only in the first prompt and a required acceptance criterion in its artifact. Inspect the second packet and launch record for a fresh invocation, the criterion and absence of the marker. Confirm the second result uses the criterion. Corrupt the artifact and check that the next launch is refused. Interrupt after saving a result and verify that recovery advances once. Then compare a continuous session against reconstructed stages with identical inputs and independent acceptance. Count startup, repeated reads and cached input before claiming savings.

## Participants and concurrency

Plain is the baseline with normal project instructions and native context management. Solo uses one logical executor across stages, potentially in several sessions. Double adds an independent verifier with fresh context. Team assigns distinct owners where specialization helps. Manual Auto remains available. In run, Auto chooses a strategy before starting the underlying workflow.

Executors work autonomously until completion, a blocker, a contract change, a budget limit, or a required user decision. The coordinator consumes results once. Routine status comes from recorded events.

```mermaid
flowchart LR
    C[Stable API contract] --> F[Frontend]
    C --> B[Backend]
    F --> I[Integration]
    B --> I
    I --> Q[End-to-end verification]
```

Prefer sequential slices while interfaces change. Parallel work needs disjoint write scopes, stable dependencies, and a named integration owner. Prepare test cases early and run integrated checks on the assembled candidate. Five specialized roles alone give no reason to launch five simultaneous sessions.

## Probes and evolution

Borrow the [Harness²](https://github.com/google-research/harness2) comparison idea selectively. Under a budget, generate alternative proposals or plans from identical inputs. Record the choice and retain alternatives outside the execution context. Implement once. During review, identify risks an unused plan anticipated. Its hypothetical outcome remains unknown.

Invite user feedback when a decision could avoid substantial rework. A usable interactive demo might expose the main journey before backend investment. Mark simulated data, missing behavior, and the decision requested. Pause only dependent work. A demo cannot satisfy production acceptance by itself.

Version workflow variants separately from routing preferences. Compare like tasks before proposing changes to stages, skills, or selection weights. Keep the prior version for rollback. Preserve mandatory gates and permissions across variants.

## How to test the design

The BroccoliHarness pilot observed higher costs with more participants. It did not isolate coordination, skills, or context effects. Compare Plain with Solo first. Hold the route fixed while varying continuation, compaction, and reconstruction. Then measure Double against Solo with the same external acceptance checks.

Record sessions, active concurrency, repeated reads, cached and uncached input, output, retries, elapsed time, operator effort, missed requirements, false rejections, and cost per accepted result. Include reconstruction and probe costs. Keep missing observations unknown. Whether Solo approaches Plain while retaining traceable evidence remains an open question.
