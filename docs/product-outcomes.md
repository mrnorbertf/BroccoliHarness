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
