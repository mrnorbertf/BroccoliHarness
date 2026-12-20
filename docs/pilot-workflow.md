# Does the Solo workflow pay for small changes?

For the three small changes in this pilot, a task note and ordinary tests were enough. Plain Codex and Broccoli Solo each delivered **6/6** correct first submissions, including **3/3** recoveries. Solo took longer in every pair. Keep the Markdown backlog independent of execution. For a single developer, the first simplification worth testing is to remove explicit self-assignment and completion records while retaining executable verification.

| Live sessions on synthetic tasks | Plain Codex | Broccoli Solo |
| --- | ---: | ---: |
| Cold start, median of three | 41.1 s | 116.7 s |
| Recovery, median of three | 39.5 s | 93.8 s |
| Total session seconds across six trials | 249.2 | 690.5 |
| Follow-up submissions required | 0 | 0 |
| Unrecovered interruptions | 0/3 | 0/3 |
| Shell calls | 25 | 116 |
| Input tokens excluding cache hits | 42,035 | 151,228 |
| Output tokens | 6,084 | 13,053 |

Solo used 2.77 times the summed process time and 3.60 times the uncached input. Its logs showed 105 workflow invocations, including 26 `work` and 26 `finish` calls for a single participant. These counts measure activity. This experiment cannot attribute the time difference to any one command. In the resumed retry trial, the agent issued a second verification while the first was still running. One succeeded, the duplicate was rejected and delivery completed without intervention.

All twelve submissions kept the original tests and the interrupted examples where present. Every suite failed on the original library. Both cold unread suites first failed at import because the export was missing. All four unread suites also rejected an implementation that returned an empty array. A separate evaluator received randomly numbered copies identified only by task and inspected all four lookup implementations for linear work.

## Measurements by session

| Task | Start | Arm | Seconds | Shell calls | Input | Cached input | Output | Tool output, KiB |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| lookup | cold | plain | 41.1 | 4 | 86,702 | 80,457 | 1,153 | 2.7 |
| lookup | cold | solo | 157.1 | 21 | 682,626 | 662,422 | 3,159 | 42.9 |
| lookup | resume | plain | 39.3 | 4 | 105,526 | 99,289 | 1,100 | 2.7 |
| lookup | resume | solo | 92.7 | 19 | 347,159 | 321,502 | 1,939 | 65.3 |
| retry | cold | plain | 39.5 | 4 | 95,850 | 88,025 | 993 | 2.7 |
| retry | cold | solo | 116.7 | 26 | 547,420 | 524,815 | 2,209 | 47.9 |
| retry | resume | plain | 45.4 | 4 | 115,780 | 107,894 | 1,017 | 2.7 |
| retry | resume | solo | 119.0 | 16 | 444,756 | 417,960 | 1,852 | 73.8 |
| unread | cold | plain | 44.4 | 5 | 122,718 | 116,618 | 966 | 2.6 |
| unread | cold | solo | 111.2 | 15 | 480,216 | 454,064 | 1,959 | 67.3 |
| unread | resume | plain | 39.5 | 4 | 115,567 | 107,825 | 855 | 2.9 |
| unread | resume | solo | 93.8 | 19 | 538,429 | 508,615 | 1,935 | 89.8 |

Input and output are cumulative CLI token counters. Cached input is included in input. Shell calls count completed command executions, which may batch multiple workflow invocations. Tool output is the UTF-8 size of logged shell results and serves as a context proxy. Peak context, a relevance score, provider billing and dollar cost were unavailable. The timing excludes setup and independent grading.

## What we measured

Six pairs cover [three briefs](../tests/pilot/inputs.mjs). Retry is a bugfix for duplicate imports by the same owner and exact URL. Unread is a feature that lists unread titles for one owner. Lookup is an improvement that replaces repeated scans while preserving object identity, order and duplicates. The original lookup used 1,010 ID reads on the held-out input, above the limit of 272.

Each run used a fresh local Git repository before its first commit. Both sides got byte-identical code, tests, task note, required test title and ignore file. Solo also got the generated instructions, roadmap, CLI, one scenario and a Node-only verification command. This isolates the small-library workflow. It excludes installation, managed Git worktrees, the full product build and UI work.

Cold starts began with the brief and a smoke test. For recovery, a fresh session inherited a failing test and a note about where work stopped. Solo also had a blocked implementation checkpoint created with the real CLI. The interruption was staged. Timing starts at the new process, so the recovery numbers exclude work before the interruption. Both sides already knew the goal.

The [independent grader](../tests/pilot/grade.mjs) was written before candidate inspection and stayed outside all trial folders. It checks unseen behavior with frozen inputs. We also ran the submitted tests, checked their names, compared the original files and replayed the tests on the broken library. A Solo delivery additionally needs a completed checkpoint with a passing scenario for the verified revision. Rework counts follow-up submissions needed after independent grading. Expected red tests during development do not count as rework.

The small fixture omits a README and commit history, so some Solo discovery commands failed harmlessly. Some plain sessions listed sibling instruction filenames. The command logs showed no reads of other solutions. This pilot says little about ambiguous handoffs, concurrent writers or multi-day tasks. Test those separately before extending the conclusion.

## Reproduction

The base was `7d785cf` on macOS with Node 24.18.0, pnpm 11.25.0 and Codex CLI 0.162.1. The CLI default model was reported as `gpt-6.1-terra` in a separate preflight. Per-turn JSON did not confirm model identity. Two sessions could run at once, with a five-minute limit per session. Each cell is one observation. Caching, machine load, model variation and overlapping runs limit the timing comparison.

From this revision, run `node tests/pilot/prepare.mjs <new-temporary-directory>` once. It prepares disposable copies without calling a model. Each trial is named by task, starting state and arm. For a live rerun, use a separate fresh Codex process in each trial directory with the same prompt and settings. Live runs consume model usage. Set `prompt` to the following text.

```text
You are a solo developer in a self-contained, pre-first-commit library. Read TASK.md and complete it now. Work only inside this folder. Follow local AGENTS.md if present. If this project uses Broccoli, use its Solo workflow through delivery (one local workflow per task, no extra approvals, setup is complete, existing scenario provided). For interruptions, continue existing work. Do not delegate, install, access the network, commit, edit the brief, or change tooling. You may update local workflow state and the roadmap. Run the tests. Report the outcome briefly.
```

```sh
codex exec --ignore-user-config --ephemeral --json -s workspace-write -c 'model_reasoning_effort="medium"' "$prompt"
```

Measure wall time around each process. Save JSON outside the trial. Score each trusted synthetic submission from the harness root with `node tests/pilot/grade.mjs <task> <absolute-path-to-library.mjs>`. Check the original smoke and interrupted tests, then rerun the resulting suite against the starting library. Keep raw traces private. Harness CI exercises the paired inputs and grader controls offline.
