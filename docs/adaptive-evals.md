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

Run `pnpm native:test --test runtime_contracts adaptive_evals` to reproduce the planner-only matrix. It uses the same requests and declared routes, with the implementation file for lookup and both the implementation and intended test files for medium and complex. That broader medium scope reflects the planned test change and deliberately differs from the one-file cold live declaration. It exercises medium risk without adding artificial risk language to the brief. The complex task is high risk under every mode because of concurrent writes.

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

## Real task replay

We replayed five accepted revision ranges from two projects. For each range, the reference was the Git diff from its known upstream commit to the accepted task head. We counted each path once per range. The four ranges in project A went from 15 to 8 paths, 19 to 7, 26 to 7 and 43 to 36. Project B went from 83 to 26. Across all five, the count fell from 186 to 84. The earlier method included 102 upstream-only paths. The revised method included none. Both found all task-owned paths.

Nine completed adaptive tasks had no recorded independent recommendation. Replaying the requests with the current repository profile exposed the recommendation in all nine cases. The replay cannot establish what the historical environment would have recommended or how many replans the change would have prevented.

### Focused verification retry

We broke a relative link in an isolated copy of a real Markdown guide and ran offline checks. We retried unchanged, changed the input while keeping the link broken, then repaired it.

| Attempt | Earlier `540590c` (ms) | Revised `3e09ded` (ms) | Both revisions |
| --- | ---: | ---: | --- |
| Cold | 5,624 | 5,929 | Failed |
| Unchanged retry | 5,810 | 4,408 | Failed |
| Changed input | 6,060 | 5,204 | Failed |
| Repaired link | 5,919 | 5,022 | Passed |

Only the unchanged retry reused the successful roadmap and OpenSpec checks. Preflight, frozen installation and Markdown checks ran again. Both input changes triggered fresh checks throughout. Each cell represents one observation. This experiment measures focused retries and provides no estimate of full CI speed.

### Historical bugfixes

Each case used isolated pre-fix source files and held-out tests that failed on those files and passed with the historical fix. Each pair used the same compact plan, with no forced choices. A single implementer ran in a fresh `gpt-6.3-astra` CLI session at low effort. The new usage reducer measured both variants. Input includes cached tokens.

| Case and recommended plan | Variant | Elapsed (ms) | Input | Cached input | Output | Held-out checks |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Reset cards before reload, Solo small | Earlier | 24,010 | 61,632 | 55,287 | 279 | 1 Playwright passed |
| Reset cards before reload, Solo small | Revised, first attempt | 25,828 | unavailable | unavailable | unavailable | Skipped |
| Reset cards before reload, Solo small | Revised, retry | 22,508 | 61,944 | 55,421 | 280 | 1 Playwright passed |
| Receipt settlement and MCP approval, Auto medium | Earlier | 26,318 | 68,549 | 59,595 | 373 | 3 Vitest passed |
| Receipt settlement and MCP approval, Auto medium | Revised | 30,360 | 65,566 | 57,385 | 357 | 3 Vitest passed |
| Stale workout writes, Team large | Earlier | 98,861 | 129,214 | 120,742 | 1,669 | Playwright timed out |
| Stale workout writes, Team large | Revised, first attempt | 65,921 | unavailable | unavailable | unavailable | Skipped |
| Stale workout writes, Team large | Revised, retry | 52,761 | 99,795 | 91,128 | 1,449 | Playwright timed out |

Both workout runs that reached Playwright failed the original check (0/1 each) while trying to click a link in a stale tab. A separate probe on the revised run passed (1/1). The tab had synchronized and the link was gone before the click. The completed status persisted after reload. The probe does not replace either failed check. The cause of the earlier timeout remains unverified.

The first revised card and workout sessions exited successfully, but the reducer rejected their streams before tests ran. The reducer now handles reconnect notifications. We could not confirm what caused either rejection.

Queue wait and billed cost were unavailable throughout. These sessions did not run the full workflow or compare execution modes. The timings show run-to-run variation and cannot establish savings.

See [Cache options](cache-options.md) for the cache comparison.

## Historical bugfix mode comparison

The local runner repeats historical bugfixes through the generated workflow with explicit Solo, Auto and Team choices. Within each case, the pre-fix source and shared task prompt matched across modes. The stage contract and role instructions varied with the plan. It records workflow phases, the sessions that actually ran, and the candidate that passed verification and reached delivery. The earlier historical replay above measured individual implementer sessions.

### Run the comparison

Use the [harness prerequisites](../README.md#run-the-starter), the harness dependencies from `pnpm install --frozen-lockfile`, and an authenticated Codex CLI with access to `gpt-6.3-astra`. Set `CODEX_APP_RUNTIME_CLI_PATH` to that executable. Provide a trusted local fixture module outside the checkout, with any test dependencies already installed. The fixture executes as the local coordinator, with the coordinator's filesystem and process permissions. Use only fixtures you have reviewed and are authorized to run. Keep the fixture, source revisions, tests and run records private.

The fixture exports a synchronous `prepare(task, directory)` that writes the pre-fix files to the supplied empty directory and returns the following:

- `files` lists the relative paths each implementer may edit. Use regular files with no symlinks.
- `goal`, `scope`, `brief` and `guide` describe the bug, planner scope, acceptance criteria and local guidance. An optional `title` sets the scenario title.
- `check(candidateDirectory)` grades a fresh copy of the declared candidate files against the fixed held-out tests and returns `{ ok, passed, failed, status, summary }`. Keep the test code, expected values and historical fix out of the agent's working directory and prompts. Return the check status as the process exit code, with `1` for the expected pre-fix failure and `0` for a passing candidate.

The same module must support local execution as `node fixture.mjs check TASK CANDIDATE_DIRECTORY`. Print one JSON check result to stdout and exit with the check status. Before launching models, confirm that the same check package fails on the pre-fix files and passes on the historical fix. The coordinator requires an actual failing baseline with zero passing checks, then requires the same number of tests to pass on the candidate.

```sh
node scripts/mode-evals.mjs "$fixture" "$task" solo --prepare
for mode in solo auto team; do
  node scripts/mode-evals.mjs "$fixture" "$task" "$mode" >> "$results"
done
node scripts/mode-evals.mjs --report < "$results"
```

Use absolute paths for the fixture and results file. Repeat the loop for each case, appending all attempts, including failures and retries, to the same JSON Lines file. The optional `--prepare` generates the workflow and opens a checkpoint in a disposable directory, then cleans up without launching models or checking the fixture boundary. The report matches evidence by case, source and grader fingerprints, shared prompt, model and effort. Keep the grader inputs and dependencies fixed across the modes since some of those dependencies live outside the fingerprinted fixture module. The report includes failed comparable attempts in mode totals and leaves aggregate metrics unavailable when required measurements are missing.

### What ran

The coordinator creates a fresh generated project, previews the plan, opens the checkpoint and drives its stage transitions. Each model-backed stage starts a fresh Codex CLI process at low effort, including stages assigned to the lead. These role sessions run serially within each attempt and do not use persistent native delegates. Only implementation can write to the candidate source folder. The coordinator copies declared files into the generated project, records assignments and their results, and checks that review, verification and delivery refer to the same candidate. The complex case keeps the independent reviewer required by the concurrency gate, including in Solo.

The card-order case uses one held-out Chromium test for keyboard focus, drag ordering, reset and reload, with narrow and wide views plus dark mode and reduced motion. The receipt case uses three held-out Vitest checks for committed receipt shape, unresolved effects and optional MCP approval revision. The concurrent workout case uses one held-out Chromium test for stale-link keyboard recovery, offline resume and persistence. Product dependencies and supporting files come from the local fixture. The generated project's full verification invokes the held-out boundary in isolation through its own CI script, so this measures a complete workflow on a reduced product fixture. The trials cover the stated acceptance boundaries of those historical changes.

Elapsed time includes project preparation, CLI starts, model sessions, local checks and workflow transitions. Cached input, uncached input and output are client-reported token counts. Queue wait and billed cost per attempt and per accepted delivery are unavailable. The sample comprises three selected bugfixes with one initial attempt per mode and fresh attempts after failed runs. Timing includes device and cache effects and cannot establish production CI performance, parallel Team throughput or average mode savings.

### Results

The first attempts delivered three of three cases in Solo, two in Auto and one in Team. We retried each failed pairing once from a fresh fixture. Both Team retries delivered. The Auto retry stopped at the same QA gate as its first attempt. All three modes delivered the same changed-file digest for cards.

| Case | Mode | Elapsed (s) | Sessions by role | Uncached input | Cached input | Output | Held-out | Outcome |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: | --- |
| Small cards | Solo | 71.817 | Lead ×2 | 14,345 | 100,359 | 901 | 1/1 | Delivered |
| Small cards | Auto | 76.551 | Lead ×2 | 14,199 | 100,182 | 855 | 1/1 | Delivered |
| Small cards | Team | 122.358 | Implementer ×2, architect, QA | 28,213 | 164,616 | 1,408 | 1/1 | Delivered |
| Medium receipt | Solo | 88.327 | Lead ×2, contract | 25,848 | 161,837 | 1,131 | 3/3 | Delivered |
| Medium receipt | Auto | 133.016 | Implementer, lead ×2, contract | 31,450 | 181,016 | 1,418 | 3/3 | Delivered |
| Medium receipt | Team | 273.833 | Implementer, architect | Unavailable | Unavailable | Unavailable | — | Architect session failed |
| Medium receipt | Team retry | 143.395 | Implementer ×2, architect, QA, contract | 40,551 | 224,872 | 1,667 | 3/3 | Delivered |
| Complex workout | Solo | 126.220 | Lead ×2, reviewer | 24,276 | 191,299 | 2,384 | 1/1 | Delivered |
| Complex workout | Auto | 134.276 | Implementer, lead ×2, QA | 30,565 | 217,817 | 2,294 | 1/1 | QA verdict blocked |
| Complex workout | Auto retry | 147.038 | Implementer, lead ×2, QA | 31,447 | 216,418 | 2,433 | 1/1 | QA verdict blocked |
| Complex workout | Team | 153.275 | Implementer ×2, architect, QA | 31,079 | 215,703 | 2,628 | 1/1 | No affirmative QA verdict |
| Complex workout | Team retry | 163.134 | Implementer ×2, architect, QA, reviewer | 36,152 | 248,507 | 2,269 | 1/1 | Delivered |

The medium Team attempt ended during the architect session before testing a candidate. The first complex Team attempt reached QA with a passing candidate check, but its record does not distinguish an explicit block from an invalid verdict format. Both complex Auto attempts passed the held-out check and returned the QA verdict `BLOCKED`. That code records the stage decision without its rationale, so it cannot establish a model refusal or a defect. The independent reviewer was retained in the plan and ran on both delivered complex attempts. No failed attempt bypassed the QA or reviewer gate.

The following totals sum attempts, including failures and retries. Elapsed time sums each trial's duration and can exceed the time spent running overlapping trials.

| Mode | Delivered / attempts | Sessions | Elapsed (s) | Uncached input | Cached input | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Solo | 3/3 | 8 | 286.364 | 64,469 | 453,495 | 4,416 |
| Auto | 2/4 | 14 | 490.881 | 107,661 | 715,433 | 7,000 |
| Team | 3/5 | 20 | 855.995 | Unavailable | Unavailable | Unavailable |

The 19 Team sessions with token records report a subtotal of 144,652 uncached input, 895,325 cached input and 8,294 output. One architect session from the first medium Team attempt lacks all three token counts. The subtotal is a lower bound on recorded Team usage.

### Execution-cost replay

The replay repeated the three anonymized cases above in Solo, Auto and Team. For each case, both sets of records match on task ID, input fingerprint, shared prompt fingerprint, grader fingerprint, model (`gpt-6.3-astra`) and effort (low). The shared fingerprint covers the common brief and instructions. Stage-specific prompts changed with bounded source context and independent verifier handoffs. Both sets were evaluated separately with `node scripts/mode-evals.mjs --report`.

| Case | Mode | Before elapsed (s) | Replay elapsed (s) | Before → replay outcome |
| --- | --- | ---: | ---: | --- |
| Small cards | Solo | 71.817 | 56.506 | Delivered → delivered |
| Small cards | Auto | 76.551 | 51.136 | Delivered → delivered |
| Small cards | Team | 122.358 | 79.977 | Delivered → delivered |
| Medium receipt | Solo | 88.327 | 84.541 | Delivered → delivered |
| Medium receipt | Auto | 133.016 | 97.034 | Delivered → delivered |
| Medium receipt | Team | 273.833 | 128.163 | Architect session failed → delivered |
| Medium receipt | Team retry | 143.395 | — | Delivered → no retry needed |
| Complex workout | Solo | 126.220 | 90.250 | Delivered → delivered |
| Complex workout | Auto | 134.276 | 95.925 | QA declined → QA declined |
| Complex workout | Auto retry | 147.038 | 88.361 | QA declined → QA declined |
| Complex workout | Team | 153.275 | 117.214 | No affirmative QA verdict → QA declined |
| Complex workout | Team retry | 163.134 | 102.426 | Delivered → QA declined |

All nine first attempts were faster. Solo, Auto and Team first attempts took 286.364 → 231.297 s, 343.843 → 244.095 s and 549.466 → 325.354 s respectively. First-attempt deliveries changed from 6/9 to 7/9. Including retries, the baseline delivered 8/9 case-mode pairings and the replay delivered 7/9. The replay gained a first-attempt Team delivery for receipt and lost the Team delivery for workout.

On cases delivered on the first attempt in both rounds, the Solo comparison covers all three cases (286.364 → 231.297 s), Auto covers cards and receipt (209.567 → 148.170 s), and Team covers cards (122.358 → 79.977 s). Uncached input in those matched successes changed from 64,469 to 60,010 in Solo, 45,649 to 44,621 in Auto and 28,213 to 28,288 in Team. These comparisons exclude failures and retries.

Each column pair in the totals below is baseline → replay. Phase counts cover entered stages, including ones that stopped early. Command counts cover completed model command executions recorded by the replay. The baseline did not capture them.

| Mode | Delivered / attempts | Elapsed (s) | Uncached input | Cached input | Output | Phases / sessions | Replay commands / context reuses |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Solo | 3/3 → 3/3 | 286.364 → 231.297 | 64,469 → 60,010 | 453,495 → 252,367 | 4,416 → 3,017 | 15/8 → 15/8 | 7/3 |
| Auto | 2/4 → 2/4 | 490.881 → 332.456 | 107,661 → 101,793 | 715,433 → 367,630 | 7,000 → 4,433 | 18/14 → 18/14 | 8/7 |
| Team | 3/5 → 2/4 | 855.995 → 427.780 | Unavailable → 128,488 | Unavailable → 456,117 | Unavailable → 5,616 | 21/20 → 18/17 | 11/9 |

All four workout attempts that reached QA in the replay passed the held-out check (1/1). Each QA session exited normally and returned a verdict classified as `verify-qa-declined`, which means the response began with `BLOCKED`. The records preserve the classification and candidate checks but omit the rationale. The coordinator stopped before full verification and delivery, and the required reviewer ran on the delivered Solo workout case.

Context reuses count reuse of the assembled local context within an attempt. Cached token counts come from the provider and reflect the input it served from cache. The replay ran up to three trials concurrently, with sequential model sessions within each trial. Elapsed totals sum individual trial durations and can exceed wall-clock time. Usage and timing reflect a small sample with different stage prompts, model responses, retry paths, scheduling and cache conditions. The Team baseline omits tokens from one failed architect session. Billed cost, cost per accepted outcome and queue wait remain unavailable. This replay cannot isolate the contribution of context reuse, verification scheduling, Cargo artifacts or synthetic fixture caching.

### Retry a QA objection

New trials that stop at `verify-qa-declined` can retain a failed check and cause as short codes in the private attempt record. A missing or unrecognized code appears as `null`. The report omits the diagnostic. Historical records have no codes to recover.

To retry an eligible decline, save its original attempt as a single JSON object in a private local file. Use the same fixture, task and mode as that attempt.

```sh
node scripts/mode-evals.mjs "$fixture" "$task" "$mode" --retry "$failed_attempt" >> "$results"
```

The coordinator records `retry-controls` and skips agent dispatch when the prior attempt is ineligible, its controls changed, or the check is unavailable. A matching retry starts from a fresh pre-fix fixture, gives the implementer the scoped correction and asks independent QA to repeat the named check on the new candidate. QA must confirm the check again before the usual isolated verification and delivery. Include the original attempt in the JSON Lines input so the report can verify the retry link. Mode totals include comparable retries. Use `retryOf` to identify assisted attempts when comparing timing and acceptance against the nine first-attempt controls.

### Recover once in the live workspace

Use trusted local files outside the candidate. Keep the JSON Lines output private.

```sh
node scripts/mode-evals.mjs "$fixture" "$task" "$mode" --criteria "$criteria" >> "$results"
node scripts/mode-evals.mjs "$fixture" "$task" "$mode" --recover --criteria "$criteria" --probe "$probe" >> "$results"
```

The criteria JSON contains the original `grader` fingerprint and a `tasks` object keyed by task ID. Each task supplies the expected `passed` count and `rows` with `criterion`, `check`, `observation` and `source`. Set `observation` to null for a gap. The first command supplies these observations after a matching successful check. QA must confirm every mandatory criterion. A supplemental item can be outside the task scope.

The second command allows one return before cleanup. A confirmed held-out failure returns to implementation. A QA decline with `missing-evidence` or `uncovered` and declared gaps returns to verification when a probe is available. The trusted module exports `probe(task, root)` and may return a promise of rows for existing gaps. The evaluator reruns the primary check first. Evidence-only recovery stops if the probe adds no observation. Fresh verification assignments, independent review and isolated full CI must succeed on the resulting revision.

With criteria enabled, reviewer and contract can report a blocked check on the exact first line in the form `BLOCKED <check> <cause> [1-based-index]`. For example, `BLOCKED coverage missing-evidence 2` identifies the second criterion row. The diagnostic is optional. Check codes include the QA codes plus `schema`, `compatibility`, `permissions` and `retry`. With `--recover` and a probe, a valid `missing-evidence` diagnostic permits one evidence recovery when the index points to a criterion with a null observation. Omitting the index requires exactly one row with a null observation. Recovery stays on the same candidate revision, starts fresh verification sessions including required independent review, and runs isolated full CI. The separate `--retry` command remains specific to eligible QA declines.

A second failure ends the trial. Omit `--probe` for defect recovery alone.

The private `recovery.failed` record holds superseded phases and sessions. The main record keeps the shared prefix and current work. Elapsed time covers the entire run and report totals include each session once. Run all three modes with matching criteria, recovery settings and probe contents. Each live trial counts toward its mode even when recovery fails. Only a separate `--retry` run needs the original attempt as a control. Legacy runs without criteria remain comparable with each other. The report omits private observations, criteria text and gate diagnostics. A saved record cannot reopen a cleaned workspace.

### Collect Team evidence before verification

For a matched cohort, add `--team-precheck` to every Solo, Auto and Team invocation. The flag requires `--recover --criteria --probe` and the report compares this policy as part of the cohort controls. Solo and Auto still use the reactive path.

Team uses the trusted probe once for known gaps after the primary check passes and before its first verification assignment. The evaluator accepts valid observations for that candidate revision. Missing or invalid observations remain gaps for the verification gates. The evaluator runs the probe at most once on the same candidate. The precheck itself adds no recovery attempt. A confirmed primary failure still allows implementation recovery on a changed candidate. The Team policy requires an independent reviewer for each trial. Assigned owners, isolated full CI and delivery gates still apply. [Matched cost comparison](cost-comparison.md)

### Replay with a planning model

Repeat the Team precheck cohort with `--planning-model gpt-6.2-sol` on all nine Harness invocations, alongside the same `--criteria`, `--recover`, `--team-precheck` and `--probe` options. Diagnosis and design run read-only on GPT-6.2 Sol at low effort. All other model sessions, including the separate Plain controls, use GPT-6.3 Astra at low effort.

Diagnosis receives the shared brief and the declared file list. When the finding names a nonblank line in a declared file and matches the current revision and digest of the declared files, design receives the brief and that finding instead of the regular source context. Design can read missing details from the declared files. If the finding is missing, invalid or stale, design uses the regular context. The specialization preserves the stage owners, criteria, candidate checks and independent gates.

The evaluator checks the workflow's effective model for each selected planning stage and includes the planning model in the criteria policy fingerprint. For opted-in trials, reporting checks the declared model for every session, including superseded recovery sessions, against the model expected at its stage. Keep the detailed records local. [Matched cost comparison](cost-comparison.md#planning-model-cohort)
