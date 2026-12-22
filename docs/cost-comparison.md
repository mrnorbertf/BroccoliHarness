# Cost per accepted result

The live comparison uses three reduced fixtures from historic fixes. They cover keyboard reordering and persistence, offline recovery with concurrent writes, and stable results after settlement. Plain, Solo, Auto and Team start from the same broken snapshot for each task and receive the same core request. The held-out primary checks run against the submitted candidate. The private historic fixtures and frozen criteria stay outside the public repository.

Record primary test acceptance separately from workflow delivery. The primary checks cover the matched behavior for all four arms. Delivery also includes the applicable workflow gates and any recorded recovery needed to finish. Both measures use the reduced fixtures, with no full product CI. Keep unsuccessful attempts in the observed cost of each arm and preserve missing usage as unknown. Estimated credits use 200 per million uncached input tokens, 10 per million cached input tokens and 1,000 per million output tokens. The estimates use client-reported tokens and do not represent billed amounts. [ChatGPT rate card](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business)

Each arm has three tasks, with one observation per task. Parallel execution lanes can overlap and elapsed times include model and command latency. The sample describes the observed runs and cannot establish a causal cost or timing difference.

## Reproduce the comparison

From the harness checkout containing the evaluation scripts, set absolute paths to the authorized historic fixture module, criteria directory, and standalone bundled probe. The original fixture module and criteria reside under `.work/p1-live/fixtures.mjs` and `.work/p0-release/live` in the initiating checkout. The recorded probe hash covers the entry file only. Use a new private output directory for each run.

```sh
ABS_FIXTURE=/absolute/path/to/fixtures.mjs
ABS_CRITERIA_DIR=/absolute/path/to/live
ABS_STANDALONE_BUNDLED_PROBE=/absolute/path/to/probe.mjs
ABS_OUTPUT_DIR=/absolute/path/to/private/output

mkdir -p "$ABS_OUTPUT_DIR"
for TASK in cards fitness receipt; do
  ROWS="$ABS_OUTPUT_DIR/$TASK.jsonl"
  node scripts/plain-evals.mjs "$ABS_FIXTURE" "$TASK" > "$ROWS" || exit 1
  for MODE in solo auto team; do
    ABS_CRITERIA="$ABS_CRITERIA_DIR/$TASK-$MODE.json"
    node scripts/mode-evals.mjs "$ABS_FIXTURE" "$TASK" "$MODE" \
      --criteria "$ABS_CRITERIA" --recover \
      --probe "$ABS_STANDALONE_BUNDLED_PROBE" >> "$ROWS" || exit 1
  done
done

cat "$ABS_OUTPUT_DIR/cards.jsonl" "$ABS_OUTPUT_DIR/fitness.jsonl" \
  "$ABS_OUTPUT_DIR/receipt.jsonl" |
  node scripts/cost-report.mjs
```
