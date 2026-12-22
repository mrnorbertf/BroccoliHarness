# Cost per accepted result

The [product-outcomes method](product-outcomes.md) extends measurement to full project snapshots, independent quality review and trusted product CI.

The live comparison uses three reduced fixtures from historic fixes. They cover keyboard reordering and persistence, offline recovery with concurrent writes, and stable results after settlement. Plain, Solo, Auto and Team start from the same broken snapshot for each task and receive the same core request. The held-out primary checks run against the submitted candidate. The private historic fixtures and frozen criteria stay outside the public repository.

Record primary test acceptance separately from workflow delivery. The primary checks cover the matched behavior for all four arms. Delivery also includes the applicable workflow gates and any recorded recovery needed to finish. Both measures use the reduced fixtures, with no full product CI. Keep unsuccessful attempts in the observed cost of each arm and preserve missing usage as unknown. Estimated credits use 200 per million uncached input tokens, 10 per million cached input tokens and 1,000 per million output tokens. The estimates use client-reported tokens and do not represent billed amounts. [ChatGPT rate card](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business)

Each arm has three tasks, with one observation per task. Parallel execution lanes can overlap and elapsed times include model and command latency. The sample describes the observed runs and cannot establish a causal cost or timing difference.

## Historical results

All 12 submissions passed the matched primary tests with Astra low. Four of nine Harness trials completed delivery. Elapsed time sums individual trial durations, including unsuccessful trials and in-place returns.

| Arm | Primary passes | Workflow deliveries | Seconds | Sessions | Uncached input | Cached input | Output | Est. total credits | Credits per primary pass | Credits per delivery |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 3/3 | — | 110.95 | 3 | 22,589 | 214,991 | 1,967 | 8.63 | 2.88 | — |
| Solo | 3/3 | 1/3 | 184.54 | 8 | 64,769 | 259,730 | 2,978 | 18.53 | 6.18 | 18.53 |
| Auto | 3/3 | 1/3 | 236.15 | 12 | 89,992 | 262,766 | 3,208 | 23.83 | 7.94 | 23.83 |
| Team | 3/3 | 2/3 | 373.14 | 18 | 142,203 | 569,286 | 5,202 | 39.34 | 13.11 | 19.67 |

Estimated credits per primary pass were 2.15×, 2.76× and 4.56× Plain for Solo, Auto and Team, respectively. Their summed elapsed times were 1.66×, 2.13× and 3.36× Plain.

| Task | Plain seconds / credits | Solo seconds / credits | Auto seconds / credits | Team seconds / credits |
| --- | ---: | ---: | ---: | ---: |
| Card order | 29.25 / 2.01 | 43.91 / 4.01 | 37.49 / 3.68 | 84.85 / 8.87 |
| Offline recovery | 53.74 / 3.93 | 76.22 / 7.35 | 121.52 / 11.73 | 134.85 / 13.96 |
| Settlement receipt | 27.97 / 2.70 | 64.41 / 7.17 | 77.14 / 8.43 | 153.44 / 16.50 |

Four trials returned from QA for in-place corrections. Two reached delivery, one ended in a QA decline, and one ended in a reviewer decline. The five final declines across all nine Harness trials comprised two contract declines, two reviewer declines and one QA decline. Passing the primary checks establishes the measured behavior at that boundary. It gives no estimate of the rate of false rejection at broader workflow gates.

The previous replay delivered six of nine Harness trials after retries, using 43 model sessions and 991.48 summed seconds. This run delivered four of nine with 38 sessions and 793.82 summed seconds for the same three Harness arms. Total estimated credits fell from 96.33 to 81.70, while estimated credits per delivery rose from 16.06 to 20.42. The differing retry and gate paths and small sample limit comparisons across runs.

## Reproduce the historical comparison

From the harness checkout at `c3f39cf`, set absolute paths to the authorized historic fixture module, shared criteria file, and standalone bundled probe. The recorded probe hash covers the entry file only. Run the following in a dedicated shell. The output directory must be new, and the individual JSONL files and summary are retained there.

```sh
ABS_FIXTURE=/absolute/path/to/fixtures.mjs
ABS_CRITERIA=/absolute/path/to/criteria.json
ABS_STANDALONE_BUNDLED_PROBE=/absolute/path/to/probe.mjs
ABS_OUTPUT_DIR=/absolute/path/to/private/output

mkdir "$ABS_OUTPUT_DIR" || exit 1
for TASK in cards fitness receipt; do
  ROWS="$ABS_OUTPUT_DIR/$TASK.jsonl"
  node scripts/plain-evals.mjs "$ABS_FIXTURE" "$TASK" > "$ROWS" || exit 1
  for MODE in solo auto team; do
    node scripts/mode-evals.mjs "$ABS_FIXTURE" "$TASK" "$MODE" \
      --criteria "$ABS_CRITERIA" --recover \
      --probe "$ABS_STANDALONE_BUNDLED_PROBE" >> "$ROWS" || exit 1
  done
done

cat "$ABS_OUTPUT_DIR/cards.jsonl" "$ABS_OUTPUT_DIR/fitness.jsonl" \
  "$ABS_OUTPUT_DIR/receipt.jsonl" > "$ABS_OUTPUT_DIR/all.jsonl" || exit 1
node scripts/cost-report.mjs < "$ABS_OUTPUT_DIR/all.jsonl" \
  > "$ABS_OUTPUT_DIR/summary.json" || exit 1
```

## Team precheck cohort

Repeat the historical commands from a checkout containing the Team precheck, with a fresh output directory and the same fixture, criteria, probe, model and effort. Add `--team-precheck` alongside `--criteria`, `--recover` and `--probe` to each of the nine Harness invocations. Run the Plain command as shown above. The policy changes evidence collection for Team alone. When the primary check passes and criteria still have gaps, Team runs the trusted probe once before dispatching its first verification assignment. Solo and Auto use reactive recovery. All required gates, including independent review, still apply. [Evaluation procedure](adaptive-evals.md#collect-team-evidence-before-verification)

The report includes `byStageRole` for each case and arm and for the arm totals. Each row attributes recorded model effort to the `stage` and `role` where it occurred. `sessions` counts all sessions once, including declines. `supersededSessions` counts the subset replaced during recovery. `sessionMs` sums session durations, while arm-level `elapsedMs` also includes the coordinator's work, such as primary checks and supplemental probes.

`uncached`, `cached` and `output` count tokens. `estimatedCredits` applies the same rates as the arm totals. A missing measurement makes the affected total `null`. Unrecognized stage or role identifiers appear as `unknown`. The breakdown excludes private observations and gate diagnostics.

### Observed results

The replay used evaluator commit `50babfc`, the same reduced source, shared prompts, primary grader, criteria and probe, and Astra at low effort. The opt-in flag changed the policy hash for all nine Harness trials. The reduced fixtures ran their own verification without full product CI. All 12 trials passed their primary checks, and eight of nine Harness trials reached delivery. Elapsed seconds sum individual trial durations. Estimated credits include failed and superseded work.

| Arm | Primary passes | Workflow deliveries | Seconds | Sessions | Est. total credits | Credits per primary pass | Credits per delivery |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 3/3 | — | 103.33 | 3 | 9.02 | 3.01 | — |
| Solo | 3/3 | 2/3 | 226.69 | 11 | 23.22 | 7.74 | 11.61 |
| Auto | 3/3 | 3/3 | 292.68 | 14 | 29.62 | 9.87 | 9.87 |
| Team | 3/3 | 3/3 | 308.65 | 16 | 31.62 | 10.54 | 10.54 |

Estimated credits per primary pass were 2.58×, 3.28× and 3.51× Plain for Solo, Auto and Team, respectively. Across the Harness arms, estimated credits rose from 81.70 to 84.46 as deliveries rose from four to eight. Estimated credits per delivery fell from 20.42 to 10.56.

| Task | Plain seconds / credits | Solo seconds / credits | Auto seconds / credits | Team seconds / credits |
| --- | ---: | ---: | ---: | ---: |
| Card order | 25.504 / 2.02 | 40.529 / 3.70 | 40.127 / 3.55 | 80.710 / 7.97 |
| Offline recovery | 53.535 / 4.07 | 81.455 / 8.64 | 117.440 / 12.68 | 100.198 / 9.98 |
| Settlement receipt | 24.288 / 2.93 | 104.704 / 10.88 | 135.110 / 13.39 | 127.740 / 13.68 |

Team went from two deliveries to three, 18 sessions to 16, and three superseded sessions to zero. Summed elapsed time fell from 373.14 to 308.65 seconds, and estimated credits per delivery fell from 19.67 to 10.54. The final plans required the same Team roles for each matched task. In the historical card-order trial, QA declined before the reviewer ran. The reviewer and contract checks ran in a different order for settlement. In the replay, design and diagnosis cost 10.13 estimated credits across six sessions. Implementation cost 8.06 across three sessions, and QA, reviewer and contract verification cost 13.43 across seven sessions.

Solo and Auto had historically stopped at the settlement contract gate. In the replay, both resolved a missing schema observation through reactive recovery and proceeded through fresh independent review. Solo resolved a missing reset observation in offline recovery, then stopped at independent review over a keyboard stale-state concern. The primary check passed. The reviewer concern remained unresolved and the run did not establish a defect.

The observed reduction was in repeated Team verification and supports collecting known evidence gaps ahead of the first verification assignment. The sample does not isolate the effect of the precheck from differences in model output, ordering or trial conditions and gives no basis for removing diagnosis, design, QA, contract or independent review.

## Planning model cohort

Repeat the [Team precheck cohort](#team-precheck-cohort) with a fresh output directory. Add `--planning-model gpt-6.2-sol` alongside `--criteria`, `--recover`, `--team-precheck` and `--probe` to all nine Harness invocations. Use the same Plain command. The opt-in runs read-only diagnosis and design on GPT-6.2 Sol at low effort and leaves GPT-6.3 Astra at low effort for execution, verification and the Plain controls. Design can reuse a compact, revision-bound diagnosis. The comparison measures the combined change in context and model. [Evaluation procedure](adaptive-evals.md#replay-with-a-planning-model)

Estimate credits per session by multiplying its uncached input, cached input and output tokens by the corresponding rates for its model and dividing by one million. The standard rates per million tokens are 50, 2.5 and 250 credits for Sol and 200, 10 and 1,000 for Astra. Sum every session once, including failed and superseded sessions, and keep affected totals unknown when usage is missing. Compare cost per primary pass and per workflow delivery separately. [ChatGPT rate card](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business)

### Observed results

The replay used evaluator commit `a339a9c`. All 12 submissions passed the matched primary checks. Seven of nine Harness trials delivered, below the prior cohort's 8/9 delivery floor. Elapsed time sums individual trial durations, and credits include failed and superseded work. Ratios use the Plain arm from this replay.

| Arm | Primary passes | Workflow deliveries | Seconds | Time vs. Plain | Sessions | Est. total credits | Credits per primary pass | Credits vs. Plain | Credits per delivery |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 3/3 | — | 114.780 | 1.00× | 3 | 8.48 | 2.83 | 1.00× | — |
| Solo | 3/3 | 3/3 | 272.287 | 2.37× | 11 | 20.55 | 6.85 | 2.42× | 6.85 |
| Auto | 3/3 | 2/3 | 309.085 | 2.69× | 13 | 21.37 | 7.12 | 2.52× | 10.68 |
| Team | 3/3 | 2/3 | 353.697 | 3.08× | 15 | 22.33 | 7.44 | 2.63× | 11.16 |

| Task | Plain seconds / credits | Solo seconds / credits | Auto seconds / credits | Team seconds / credits |
| --- | ---: | ---: | ---: | ---: |
| Card order | 27.302 / 1.84 | 46.508 / 2.47 | 42.678 / 2.32 | 92.960 / 6.25 |
| Offline recovery | 57.969 / 4.05 | 99.251 / 7.77 | 117.983 / 8.28 | 111.749 / 6.03 |
| Settlement receipt | 29.509 / 2.60 | 126.528 / 10.31 | 148.424 / 10.77 | 148.988 / 10.05 |

| Diagnosis and design | Team precheck cohort | Planning model cohort |
| --- | ---: | ---: |
| Sessions | 14 | 14 |
| Est. credits | 24.07535 | 6.93499 |
| Summed session time (ms) | 197,481 | 220,655 |
| Uncached input tokens | 94,081 | 100,572 |
| Cached input tokens | 291,715 | 385,256 |
| Output tokens | 2,342 | 3,773 |
| Completed model commands | 10 | 13 |

Design reused the compact finding in all five trials that ran diagnosis. Planning credits fell by 71%, while summed planning session time increased by 12% and token and command counts rose. Applying Astra rates to the replay's planning tokens gives 27.73996 credits. That figure is a rate calculation on the observed Sol usage. An Astra rerun could use a different number of tokens.

Across the nine Harness trials, estimated workflow credits fell from 84.46132 to 64.24983 and credits per delivery fell from 10.56 to 9.18. Summed trial time rose from 828.013 to 935.069 seconds. Solo gained a delivery. Auto and Team both stopped at QA on offline recovery with a reset stale-state concern despite positive supplemental probe evidence. The concern remained unresolved and the runs did not establish a defect. Both trials stopped before independent review, so part of the measured cost change reflects different gate paths.

The replay combined a change in model with a change in context. The small sample and differences in gate paths, model output and trial conditions limit causal conclusions. The replay missed the delivery floor, so the planning model remains opt-in.
