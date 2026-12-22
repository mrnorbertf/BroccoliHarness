# Product outcomes

Compare plain Codex, Solo, Auto and Team on the same full historical project snapshots. The first pilot uses the parent of personalOS `2c1231a` and the parent of FilmSpec `21f3906`. The [reduced fixtures](cost-comparison.md) remain fast regressions.

## Prepare a matched trial

1. Export each entire source tree from its fixed historical parent into a fresh repository with no remotes or future history. Use an isolated copy per arm. Record the common snapshot, task brief and evaluator protocol fingerprints before applying arm-specific guidance. Preserve the product instructions and checks in all arms. Apply the current Harness overlay for Solo, Auto and Team and log its revision.
2. Run the same brief in one fresh native Codex session per attempt. Use GPT-6.3 Astra at low effort for the pilot, including specialists. Record the observed settings and deviations. Hold back the historical fix, private acceptance material and target-file hints. Freeze the submitted product snapshot at handoff and record the workflow state separately.
3. Outside the candidate workspace, run independent held-out checks, a quality review without arm or workflow labels, and full product CI under evaluator control. Calibrate the checks against the historical base before running candidates. Bind all three verdicts to the frozen candidate digest. A decisive product failure rejects the candidate, while three passing verdicts accept it. Evidence from a different snapshot, an infrastructure failure or an unavailable verdict leaves that gate unresolved. A candidate with unresolved evidence and no decisive failure is incomplete.
4. Record every attempt in order, including failed and superseded work. Measure wall time for each attempt and record active developer intervention time separately. Count each measured model response once across the lead and specialists. Use an unknown usage value when coverage is incomplete. Track evaluator time, interventions and protocol deviations separately in the pilot notes.

Keep raw reports, adjudication details, commands, fixtures and telemetry in private storage. Publish aggregate observations and explain gaps. A pilot with two historical cases describes those runs. Repeated comparisons and related follow-up tasks require a separate evaluation.

## Generate a report

```sh
node scripts/product-outcomes.mjs < .work/product-outcomes/runs.json > .work/product-outcomes/report.json
```

Supply a JSON array with one record per task, repetition and arm. Task labels and attempt IDs should be safe to report or share within the evaluator's data boundary. The reporter checks record structure and matching. The evaluator must establish the provenance of evidence before writing the input.

| Field | Input |
| --- | --- |
| `task`, `repetition`, `arm` | Task label, positive integer and one of `plain`, `solo`, `auto`, `team` |
| `source`, `brief`, `protocol` | Nonempty fingerprints that match across the four arms |
| `workflow` | Harness workflow state label or `null`. Plain uses `null`. |
| `attempts` | Nonempty array in submission order. The last attempt determines acceptance. |
| `attempt.id`, `attempt.candidate` | Globally unique attempt label and candidate digest or `null` if none was submitted |
| `attempt.elapsedSeconds`, `attempt.developerSeconds` | Nonnegative wall time and developer effort in seconds, or `null` for unknown |
| `attempt.usage` | Nonempty array of measured `{model, input, cached, output}` token records or `null` for incomplete observations. Cached tokens are included in input. |
| `attempt.evidence` | Object with `heldOut`, `review` and `ci`. Each is `null` or `{candidate, status}` with `pass` or `fail`. |

The report shows each task and arm with its outcome, workflow state, attempt count and effort. Arm totals sum all attempts from matched groups, including retries. Credits and elapsed time per accepted result divide the respective totals by final accepted submissions. A zero denominator or missing effort leaves the affected ratio unavailable. Excluded comparisons carry reasons and set a nonzero exit code. Malformed inputs that cannot be attributed to a comparison fail the entire report.

Estimated credits use the local [historical rate basis](cost-comparison.md). Rates per million uncached input, cached input and output tokens are 200, 10 and 1,000 for Astra and 50, 2.5 and 250 for Sol. An unpriced model leaves the affected estimate unknown. Billed USD remains unavailable.

## First pilot

The pilot used Harness revision `6c578cd` and one repetition per project and arm, for eight submissions.

| Project | Base commit | Starting tree | Historical fix | Task |
| --- | --- | --- | --- | --- |
| personalOS | `8fa0f1b3efaa` | `55d8817fbdf6` | `2c1231a` | Enforce assistant run deadlines when synchronous work delays the timer callback. |
| FilmSpec | `be84e44afd1b` | `087e159ff482` | `21f3906` | Return stable committed receipts after owner settlement and preserve reviewed approval revisions through task inspection. |

Plain Codex kept ordinary project documentation. Harness arms used project-specific overlays from the same starting tree. The evaluator extracted product-only patches. All six Harness arms reached an active verify checkpoint for external CI handoff. Workflow delivery and product acceptance remain separate. All eight candidates passed the held-out checks and blinded quality review. Trusted product CI accepted all four personalOS candidates. All four FilmSpec candidates remain incomplete because the same baseline CI blocker prevented a trusted pass.

Solver measurements use the observed Astra low token rates above. Input totals include cached tokens. Seconds are elapsed time to handoff, measured independently per attempt.

| Project | Arm | Solver seconds | Input | Cached | Output | Est. solver credits | Judge seconds | Est. judge credits |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| personalOS | Plain | 59.52 | 110,135 | 100,048 | 1,264 | 4.28 | 26.64 | 4.02 |
| personalOS | Solo | 105.06 | 297,007 | 270,596 | 2,086 | 10.07 | 23.42 | 3.83 |
| personalOS | Auto | 166.68 | 1,058,848 | 1,012,151 | 4,099 | 23.56 | 16.05 | 3.73 |
| personalOS | Team | 193.26 | 1,673,378 | 1,615,996 | 5,948 | 33.58 | 22.62 | 4.21 |
| FilmSpec | Plain | 74.91 | 155,955 | 143,140 | 2,009 | 6.00 | 21.41 | 4.19 |
| FilmSpec | Solo | 146.07 | 550,800 | 516,566 | 2,745 | 14.76 | 26.41 | 4.11 |
| FilmSpec | Auto | 189.35 | 980,654 | 934,856 | 4,953 | 23.46 | 27.52 | 4.69 |
| FilmSpec | Team | 289.85 | 2,453,456 | 2,384,575 | 8,500 | 46.12 | 17.59 | 3.91 |

The eight judged submissions took 181.66 seconds and an estimated 32.70 credits in total. A separate FilmSpec calibration returned an unknown verdict and used 20.94 seconds and 4.06 credits. The solver had zero retries. One FilmSpec Plain preflight exited before a model call in 0.02 seconds.

| Arm | Solver seconds | Lead credits | Specialist credits | Cached input credits | CLI threads | Workflow assignments | Replans |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 134.44 | 10.29 | 0.00 | 2.43 | 2 | — | — |
| Solo | 251.13 | 23.24 | 1.59 | 7.87 | 3 | 1 | 3 |
| Auto | 356.03 | 32.48 | 14.54 | 19.47 | 8 | 7 | 3 |
| Team | 483.11 | 50.67 | 29.04 | 40.01 | 13 | 19 | 3 |

Cached input credits are included in the lead and specialist totals. They account for 69.78 of 161.84 estimated solver credits. Lead threads accounted for 94% of Solo, 69% of Auto and 64% of Team solver credits. Workflow history recorded nine replans, five in FilmSpec (Solo 1, Auto 2, Team 2) and four in personalOS (Solo 2, Auto 1, Team 1). There were 27 assignment starts, including one canceled Team assignment. The 26 CLI threads include eight lead threads and 18 specialist threads. Assignment starts count workflow events and can share a CLI thread.

### Product CI and accepted outcomes

| Arm | personalOS CI seconds | FilmSpec final CI seconds | FilmSpec infrastructure attempt seconds |
| --- | ---: | ---: | ---: |
| Plain | 162.77 | 2,514.05 | 1,193.72 |
| Solo | 148.80 | 2,441.96 | — |
| Auto | 195.26 | 2,479.11 | 798.24 |
| Team | 196.29 | 2,331.62 | — |

The evaluator retried two FilmSpec CI runs after infrastructure failures. All four final FilmSpec runs completed builds and coverage, with 207 browser tests passing and one skipped each. They failed at the unchanged baseline npm audit. The 19 findings, including four high severity findings, matched the clean original baseline after normalization. A trusted CI pass remained unavailable for each FilmSpec candidate. This is a baseline blocker for the acceptance gate.

Each arm had one accepted personalOS result and one incomplete FilmSpec result. The ratios below include both solver attempts per arm, including the incomplete FilmSpec attempt. Evaluation time and credits are reported separately above. With one acceptance per arm, the per-accepted figures equal the observed solver totals.

| Arm | Accepted / submitted | Solver seconds per accepted result | Est. solver credits per accepted result | Time vs. Plain | Credits vs. Plain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Plain | 1/2 | 134.44 | 10.29 | 1.00× | 1.00× |
| Solo | 1/2 | 251.13 | 24.83 | 1.87× | 2.41× |
| Auto | 1/2 | 356.03 | 47.02 | 2.65× | 4.57× |
| Team | 1/2 | 483.11 | 79.71 | 3.59× | 7.75× |

The judge received candidate material without arm labels or workflow verdicts. Patch contents can still provide clues about the arm. Runs shared one machine and could overlap, so summed durations reflect observed attempt effort, with possible contention. Active manual intervention time is unknown. The pilot did not measure defect or false-positive rates. The differences describe this pilot and cannot establish a causal effect of workflow mode on cost, time or quality.
