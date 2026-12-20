# Solo workflow overhead

All 20 first submissions passed the independent behavior checks. Each arm recovered five interrupted tasks. Solo delivered all ten verified revisions with no self-assignments. The plain task note was faster in every pair. This sample shows a smaller workflow cost on simple work and no observed acceptance advantage.

## Matched runs

Totals cover both cold and resumed sessions. Each pair contains one plain session and one Solo session.

| Difficulty | Pairs | Plain seconds | Solo seconds | Solo overhead per task | Plain uncached input | Solo uncached input | Solo workflow calls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Simple | 6 | 232.0 | 389.8 | +26.3 s | 41,825 | 121,254 | 27 |
| Medium | 2 | 82.0 | 146.6 | +32.3 s | 14,712 | 45,854 | 12 |
| Complex | 2 | 100.5 | 145.9 | +22.7 s | 14,423 | 49,750 | 12 |
| All | 10 | 414.5 | 682.3 | +26.8 s | 70,960 | 216,858 | 51 |

The medium cold start kept planning. The complex cold start chose the compact route for an in-memory change with multiple interacting rules. It still executed verification, plus two status queries and one report query. It passed the held-out checks, but this is a routing miss. File count alone cannot determine risk. The revised instructions retain planning for concurrent writes and access rules. The CLI can enforce declared scopes and required roles. It cannot infer every undeclared risk from the task description.

## Same small tasks before and after

Each column covers three briefs, each from a cold start and after an interruption. All six first submissions in each column passed independent grading. Neither arm needed a follow-up submission. Each recovered all three interrupted tasks.

| Metric | Plain, first pilot | Solo, first pilot | Plain, repeat | Solo, repeat |
| --- | ---: | ---: | ---: | ---: |
| Total session seconds | 249.2 | 690.5 | 232.0 | 389.8 |
| Median cold start, seconds | 41.1 | 116.7 | 38.5 | 65.8 |
| Median recovery, seconds | 39.5 | 93.8 | 38.0 | 61.9 |
| Shell calls | 25 | 116 | 24 | 79 |
| Workflow invocations | 0 | 105 | 0 | 27 |
| Self-assignment and completion calls | 0 | 52 | 0 | 0 |
| Uncached input tokens | 42,035 | 151,228 | 41,825 | 121,254 |
| Output tokens | 6,084 | 13,053 | 6,254 | 9,175 |

All three new Solo starts chose the compact path. Each used four calls, covering start, implementation pass, verification and delivery. Each staged recovery used five calls, including status and resume. The CLI still wrote the report and checked the revision. There were no duplicate verification calls in these six runs.

Across the small tasks, Solo's summed time fell 43.5% and workflow calls fell 74.3%. Plain time also fell 6.9%. Solo still took 1.68 times the concurrent plain sample's total session time and 2.90 times its uncached input. The command reduction is directly observable. The timing difference also reflects run-to-run variation.

## What a cheaper model would need to beat

For the six small sessions, the separate token counts were 41,825 uncached input, 562,783 cached input and 6,254 output for plain, versus 121,254, 1,761,171 and 9,175 for Solo. The runner set medium reasoning effort and left model selection at the client default. It did not pin a model or capture billed credits. No model price comparison can be inferred from these times.

For a separate [model comparison](agent-models.md#comparing-costs), hold the workflow, permissions, starting revision, tests and prompts constant. Pin and record the model for each attempt. Compare first-pass acceptance, missed errors, elapsed time and total billed credits divided by accepted tasks. Include planning, failed attempts, verification and escalation. Keep the checks identical and report the cost of a stronger fallback after failure. A slower model may be worthwhile when quality holds and the time fits the user's budget.

## Individual sessions

| Task | Start | Arm | Seconds | Shell calls | Workflow calls | Uncached input | Output |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| lookup | cold | plain | 38.5 | 4 | 0 | 6,399 | 1,277 |
| lookup | cold | solo | 65.8 | 12 | 4 | 18,948 | 1,775 |
| lookup | resume | plain | 35.5 | 4 | 0 | 6,212 | 1,117 |
| lookup | resume | solo | 54.6 | 9 | 5 | 19,603 | 1,427 |
| retry | cold | plain | 45.3 | 4 | 0 | 7,634 | 949 |
| retry | cold | solo | 84.2 | 15 | 4 | 23,170 | 1,764 |
| retry | resume | plain | 39.9 | 4 | 0 | 5,998 | 1,028 |
| retry | resume | solo | 61.9 | 16 | 5 | 20,758 | 1,479 |
| unread | cold | plain | 34.8 | 4 | 0 | 7,528 | 840 |
| unread | cold | solo | 56.8 | 13 | 4 | 18,350 | 1,317 |
| unread | resume | plain | 38.0 | 4 | 0 | 8,054 | 1,043 |
| unread | resume | solo | 66.5 | 14 | 5 | 20,425 | 1,413 |
| medium | cold | plain | 42.0 | 4 | 0 | 8,119 | 1,288 |
| medium | cold | solo | 76.8 | 16 | 7 | 22,445 | 2,052 |
| medium | resume | plain | 40.0 | 4 | 0 | 6,593 | 1,197 |
| medium | resume | solo | 69.8 | 12 | 5 | 23,409 | 1,948 |
| complex | cold | plain | 51.0 | 4 | 0 | 7,046 | 1,788 |
| complex | cold | solo | 69.2 | 11 | 7 | 22,456 | 2,255 |
| complex | resume | plain | 49.5 | 4 | 0 | 7,377 | 1,856 |
| complex | resume | solo | 76.7 | 20 | 5 | 27,294 | 2,410 |
## How to interpret the numbers

We repeated the [first pilot](pilot-workflow.md) on the same machine with Codex CLI 0.162.1 and Node 24.18.0. A single developer can use several agents. This comparison fixes execution to one agent in both arms to isolate the change to Solo. It does not measure adaptive mode selection, Auto, Team or a full application build.

Each pair received identical code, initial tests, task text and required test title. The plain arm had a Markdown task and ordinary tests. The Solo arm added the generated harness, roadmap, one scenario and its Node verification command. Both used pre-first-commit Git repositories. The runner allowed two simultaneous sessions and 300 seconds per session. Wall time includes model and command latency, with one observation per cell. Timing variation, cache hits and overlapping processes limit comparisons across dates.

The three [small tasks](../tests/pilot/inputs.mjs) are unchanged. The [two additional tasks](../tests/pilot/scale.mjs) have no historical baseline.

- **Medium** covers an owner-scoped batch import. Validation applies to the whole batch, including duplicates. Existing rows retain their identity and order.
- **Complex** combines optimistic concurrency, isolation between owners, replay after a lost response and rejection of changed payloads under the same request ID. It runs in memory. It does not test database durability or process restarts.

Cold sessions started from the brief. Resumed sessions inherited the same failing test and handoff note. Solo also inherited a staged checkpoint blocked at implementation. This checks compatibility with existing work. Recovery time starts at the new session and excludes setup. Loss of a response in the complex task is a separate application-level case.

The [original](../tests/pilot/grade.mjs) and [extended](../tests/pilot/grade-scale.mjs) graders use held-out inputs. Grading uses numbered copies of the submitted module with the arm hidden. We also check the original files, named tests, regression on the starting library and Solo's saved verification revision and roadmap. Rework counts follow-up submissions after grading. A failing test written before implementation is expected.

Shell calls count completed command executions. A single call may contain several workflow invocations. Workflow counts use the commands actually printed by pnpm. Token counts come from the CLI, with cached input subtracted from total input. Dollar cost, peak context occupancy and per-session model identity were unavailable.

## Reproduction

Use the [same prompt and CLI settings](pilot-workflow.md#reproduction) on the pilot implementation at `62a9598`. The later CLI hint changes were tested separately. The later instruction to retain planning for access rules and concurrent writes was prompted by this experiment and has not been retested live. Run `node tests/pilot/prepare.mjs <new-temporary-directory>` from the harness root. Use one fresh session in each of the 20 trial directories. Exclude the generator's starter directory. Use `grade.mjs` for retry, unread and lookup, and `grade-scale.mjs` for medium and complex. Both take the task name and an absolute path to a trusted synthetic submission. Keep traces outside the trial directories. CI checks fixtures offline and never launches a model.
