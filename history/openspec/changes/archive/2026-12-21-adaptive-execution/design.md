## Context

The harness and generated projects share the workflow scripts. Version 1 checkpoints already hold adaptive decisions, event history, a starting revision and focused verification evidence. Extend these records additively. Keep the lead as the single writer.

## Decisions

1. At adaptive start, use the existing planner on the goal, file hints, project rules and real capacity limits before applying explicit planning choices. Save a compact recommendation with reasons alongside the effective choices. Record the reason for any difference using the supplied explanation or the specific explicit choice. Keep mandatory risk gates and preserve the original recommendation through replanning. Status and reports must tolerate a missing historical recommendation.
2. In verification-plan, resolve the registered local base branch. Only narrow ownership when the original verification base precedes that upstream revision and the upstream revision is an ancestor of task HEAD. Compare the task against that revision including staged, unstaged and untracked changes. A task edit to an upstream file still counts. Use owned changes for adaptive growth and implementation evidence. Preserve inherited workspace checks, prior gates and the original base for composed verification. On ambiguous history keep conservative scope and full checks.
3. Accept optional allowlisted per-event observations through the existing client boundary. Validate model identifiers, nonnegative finite durations and costs with documented units, and integer token counts. Include nested observations in replay identity while preserving old event digests. Reject conflicting retries. Report each observation once, distinguish unavailable fields from zero and avoid double counting cached input. Keep raw client logs outside checkpoints and reports. Separate measured wait and execution from stage elapsed time.
4. Extend isolated focused verification to retain successful independent steps after a failure. Require an exact verification key and intact evidence. Bind reuse to task, revision, plan, environment, tool versions and check definitions. Run preflight again and prioritize failed checks within dependency constraints. Rerun prerequisites that produce required artifacts. Show reused steps and source evidence separately from fresh timings. Never accept caller-supplied skips. Full CI runs fresh against the composed integration candidate.

## Compatibility and recovery

Keep current CLI calls and generated-project defaults. Treat missing measurements as unavailable and incompatible retry records as cache misses. Roll back shared scripts and template changes together. Preserve history and run full verification if reuse is uncertain. No external services or new permissions are required.
