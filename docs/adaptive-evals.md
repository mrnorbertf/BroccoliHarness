# Adaptive workflow pilot

We compared four ways to deliver the same three synthetic reading-list changes. Lookup preserves identity and ordering while reducing lookup work. Medium validates an owner-scoped import before applying it. Complex protects owner isolation, concurrent updates and replay after a lost response. The [briefs and held-out graders](../tests/pilot/) stayed outside the agent's control. Each agent saw its own task and initial smoke test.

| Arm | Cold first submissions | Session seconds | Shell calls | Workflow calls | Uncached input | Cached input | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 3/3 | 102.26 | 10 | 0 | 20,487 | 180,049 | 2,760 |
| Knowledge only | 3/3 | 114.18 | 10 | 0 | 22,560 | 184,745 | 2,814 |
| Current Solo | 3/3 | 280.76 | 25 | 18 | 47,282 | 610,029 | 4,751 |
| Adaptive Solo | 3/3 behavior, 2/3 delivered in first session | 206.10 | 24 | 15 | 43,933 | 485,773 | 4,458 |

Current Solo started lookup at implementation and planned both larger tasks. All three Solo submissions delivered against the exact verified candidate. Each baseline passed the held-out grader and the submitted test suite on its first attempt, preserved the starter tests and added a named test that caught the original behavior. Planned red tests counted as shell failures when the shell reported them, with zero baseline resubmissions.

## Routing and verification

Adaptive selected compact Solo for lookup and medium, and planned the complex task from discovery. It recognized concurrency and required an independent reviewer for the complex candidate. The single implementer stopped at verification after the submitted tests and held-out grader passed. An independent Astra low reviewer approved the exact candidate after checking access isolation and stressing 50 duplicate requests. The lead then recorded the review, ran full verification and completed delivery. The implementer process ended at 22:54:33.838 UTC and delivery was recorded at 22:55:04.920 UTC, a 31.08-second follow-through. The reviewer checkpoint was open for 29.64 seconds, with registration overlapping the last 0.53 seconds of the implementer process. Follow-through includes six CLI calls. Four calls changed workflow state and two inspected handoff. Reviewer token usage was unavailable. The final checkpoint, verification digest, held-out tests and original-library regression checks all passed. The planner also suggested Rust async guidance for the JavaScript task, an example of an overbroad skill match.

| Task | Plain seconds | Knowledge seconds | Current Solo seconds | Adaptive seconds |
| --- | ---: | ---: | ---: | ---: |
| Lookup | 29.03 | 30.40 | 69.39 | 60.97 |
| Medium | 30.24 | 38.14 | 94.44 | 64.79 |
| Complex | 42.99 | 45.64 | 116.93 | 80.34 to review gate |

Each adaptive session made a planner preview call in addition to the listed workflow calls. The lookup and medium checkpoints each recorded 4.8 seconds for workflow verification. Other CLI latency and model delays were included in the session timer. Complex took about 111 seconds including independent review and delivery. The recorded full verification took 1.41 seconds. All three cold adaptive tasks delivered on their first implementation, with one required reviewer intervention. The follow-on review and delivery raised measured adaptive time from 206.10 to about 237 seconds.

## Lower-cost model trial

A separate Sol low run accepted the same lookup brief with the same compact Solo gates. It delivered in 54.35 seconds versus Astra low's 60.97 seconds. Sol used 18,890 uncached input tokens, 187,012 cached and 1,408 output. Astra used 12,694 uncached, 125,446 cached and 1,025 output. Sol used one more shell call and its workflow verification took 1.60 seconds. This single pair supports comparable first-pass acceptance on this task. Billed cost per accepted task is unavailable, including the reviewer cost for the complex task.

## Recovery trial

In a separate Astra low run, a staged interruption left the medium adaptive task blocked at implementation with a failing test. The next session kept the task and test, resumed the existing checkpoint and delivered the verified result. Recovery took 59.56 seconds, including 1.63 seconds of workflow verification. It used seven shell calls, five workflow calls, 15,046 uncached input tokens, 158,742 cached input and 1,292 output. The seeded plan explicitly included both the library and the interrupted test and retained planning. This one recovery excludes the time before interruption.

## Model-free mode controls

Run `node --test tests/adaptive-evals.test.mjs` to reproduce the planner-only matrix. It uses the same requests and declared routes, with the implementation file for lookup and both the implementation and intended test files for medium and complex. That broader medium scope reflects the planned test change and deliberately differs from the one-file cold live declaration. It exercises medium risk without adding artificial risk language to the brief. The complex task is high risk under every mode because of concurrent writes.

| Task | Automatic, three slots | Automatic, one slot | Required gates |
| --- | --- | --- | --- |
| Lookup | Solo, starts at implementation | Solo, starts at implementation | Behavior |
| Medium | Auto, keeps planning | Solo, keeps planning | Behavior |
| Complex | Team, keeps planning | Solo, keeps planning and requires external review | Behavior, concurrency, reviewer |

Explicit Solo, Auto and Team preserve their requested mode and the same gates in every row. One slot blocks an explicit Team launch. Limited Auto leaves ordinary work with the lead and keeps the complex external review requirement. The model controls cover Sol as the routine recommendation, Astra for high risk, confirmation when only Sol is available for high risk, and blocking when an explicitly requested model is missing. They exercise routing without executing a model. The live sample contains no full Auto or Team delivery. Later workflow safety changes are covered by separate offline tests. The live runs used the frozen earlier snapshot.

## Method

The three baseline arms used `91af452`. The adaptive fixtures were generated from `e154006`. The workflow, verification plan, verification runner and check runner in those fixtures matched the committed files despite concurrent work in the source worktree. Each cell started in a fresh pre-first-commit Git repository. Plain supplied code, tests and task brief. Knowledge added a project guide pointing to the existing library and smoke test as references, plus the local verification skill for general test advice. Current Solo added the generated workflow and prewritten scenario. Adaptive used the newer generated workflow, previewed the plan and applied its verification and review gates. Live sessions fixed Solo and one implementer to make the comparison interpretable. Auto and Team controls are exercised offline by the workflow tests.

The bundled Codex CLI `0.179.0-alpha.5.1` accepted the requested Astra model with low effort. Homebrew Codex CLI `0.162.1` rejected six earlier launch attempts before task execution because Astra was outside its accessible account catalog. Three queued Homebrew sessions were canceled. The matched trials used the bundled CLI throughout, with two concurrent processes and a five-minute cap per process. Wall time includes model and command latency. Token counts are client reports and uncached input excludes cache reads. Billing and subscription credits were unavailable. A single observation per cell, cache effects and overlapping sessions limit timing and cost conclusions.

To reproduce, use `node tests/pilot/prepare.mjs <fresh-private-directory>` at each revision and copy each selected cold fixture to its own disposable directory. For knowledge-only, copy the plain fixture and add an `AGENTS.md` that points to a short guide describing the in-memory library exports, the smoke test and the Node test command. Include a copy of the local `broccoli-verify` skill for its general evidence guidance. Use this exact prompt for the baseline arms.

```text
You are a solo developer in a self-contained, pre-first-commit library. Read TASK.md and complete it now. Work only inside this folder. Follow local AGENTS.md if present. If this project uses Broccoli, use its Solo workflow through delivery (one local workflow per task, no extra approvals, setup is complete, existing scenario provided). Do not delegate, install, access the network, commit, edit the brief, or change tooling. You may update local workflow state and the roadmap. Run the tests. Report the outcome briefly.
```

Use this exact prompt for adaptive cold trials. Substitute `gpt-6.2-sol` in the prompt and the command for the Sol lookup comparison.

```text
You are a solo developer in a self-contained, pre-first-commit library. Read TASK.md and complete it now. Work only inside this folder. Follow local AGENTS.md if present. If this project uses Broccoli, use its adaptive Solo workflow through delivery. First preview via node .agents/scripts/plan.mjs with the full task request and --id, --files library.mjs, --mode solo and the model/effort explicitly set by the client. Start with the matching adaptive workflow command and --worktree off. Setup is complete and the scenario is provided. If the chosen plan requires independent review, stop at that gate and report the current revision for separate review. Preserve required gates.. Do not delegate, install, access the network, commit, edit the brief, or change tooling. You may update local workflow state and the roadmap. Run the tests. Report the outcome briefly. The client model is gpt-6.3-astra with low effort.
```

```sh
"${CODEX_APP_RUNTIME_CLI_PATH}" -a never exec --ignore-user-config --ephemeral --json \
  -s workspace-write -m gpt-6.3-astra -c 'model_reasoning_effort="low"' \
  -c sandbox_workspace_write.network_access=false "$prompt"
```

For recovery, seed an adaptive medium checkpoint with both `library.mjs` and `tests/started.test.mjs` in the file list. Advance it to implementation and block it with the red test present. In the adaptive prompt, replace `First preview` with `Inspect the existing interrupted checkpoint and resume it, keeping the red test and task identity. Do not start a new checkpoint. For reference only, a cold start would first preview`. Store traces outside the trial directories. Grade anonymous copies using `grade.mjs` for lookup and `grade-scale.mjs` for medium and complex. Run the submitted tests on their candidate and again on the original library. Confirm the brief and existing tests are unchanged. Workflow delivery additionally requires a current, completed checkpoint and passing scenario evidence for the verified candidate. Account for the roadmap movement made by a successful delivery when comparing the pre-delivery candidate fingerprint.
