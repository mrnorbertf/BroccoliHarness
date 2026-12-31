# Real-world workflow baseline

The harness collector reads local project histories and writes versioned aggregate JSON to stdout. Cohort numbers follow the argument order.

```sh
node scripts/real-world-baseline.mjs /path/to/project-a /path/to/project-b
```

An optional `--usage FILE` after either root supplies separate project totals as JSON. Supported fields are `inputTokens`, `outputTokens` and `costUsd`. Supply totals covering the checkpoints under study. The collector cannot align usage to tasks or verify its coverage. A missing or invalid value is `null`. A missing or invalid feedback journal is also `null`.

## Observed sample

These are two local product checkouts with ongoing and completed histories. The numbers below reflect the checkpoints on disk at collection time.

| Measure | Cohort 1 | Cohort 2 |
| --- | ---: | ---: |
| Read checkpoints / done | 23 / 21 | 25 / 23 |
| Completed with a distinct recorded reviewer / coverage unknown | 12 / 9 | 2 / 21 |
| Checkpoints with timeline / unreadable checkpoints | 23 / 0 | 25 / 0 |
| Total elapsed | 5.30 h | 37.13 h |
| Measured verification within elapsed | 0.53 h | 0.55 h |
| Recorded blocked time | 0.00 h | 9.88 h |
| Other elapsed | 4.77 h | 26.70 h |
| All verification attempts / timed attempts | 14 / 9 | 23 / 20 |
| Verification passed / blocked | 14 / 0 | 19 / 4 |
| Recorded steps passed / failed / reused | 151 / 0 / 0 | 33 / 1 / 0 |
| Capture pointers / scenario rows | 11 / 0 | 18 / 0 |
| Work / finish events, all agents | 158 / 153 | 159 / 156 |
| Work / finish events, lead | 100 / 99 | 113 / 113 |
| Returns to earlier or same stage | 9 | 5 |
| Explicit blocks / resumes | 0 / 0 | 22 / 25 |
| Workflow journal events / explicit observations | 29 / 2 | 43 / 5 |
| Explicit correction / failure observations | 1 / 0 | 2 / 2 |
| Skill / guide / external reference mentions | 0 / 28 / 1 | 1 / 67 / 0 |
| Input tokens / output tokens / USD | Unavailable | Unavailable |

The four blocked verification attempts and one recorded failed step in Cohort 2 show where the workflow flagged problems. The checkpoint and feedback records can describe the same incident, so their counts are reported separately. There was no structured scenario evidence in either history. Capture pointers record a destination for artifacts and give no capture count.

An explicit correction reported poor keyboard focus visibility after green CI. Another observation reported that clean verification trees lacked local fixtures needed by a check. These reports show types of gaps the histories surfaced. They provide no estimate of how often the gaps occur or whether the fixes generalized.

## Method

- Read regular top-level workflow YAML and the existing feedback journal. Ignore worktrees, report contents and synthetic feedback. Export only fixed fields and counts. Paths, work titles, task and agent identifiers, timestamps and free text stay local.
- Sum per-task intervals from the start through the last recorded event. Active or blocked work is measured only through its last event. Histories lacking a start, a second event or ordered usable timestamps and statuses have no timeline. Different tasks can overlap, so summed hours can exceed project calendar time.
- Attribute each interval whose opening event left the task blocked to blocked time. Attribute recorded verification runtime up to the size of its preceding nonblocked interval. Count only the current runtime on reuse. Report measured runtime that cannot fit in the timeline separately. Here all reported verification runtime fits in the timeline.
- Other elapsed includes implementation, waits, inactivity, checkpoint overhead and verification with no timing record. Work and finish counts measure command events, including updates and lead self-assignment. They give no duration per command. Return and reclassification counts indicate recorded replanning and rework, with no breakdown of the effort involved.
- Count a distinct recorded reviewer when a reviewer other than the lead or any recorded implementer has matching work and finish events on the accepted revision before its passing verification. The journal establishes a recorded assignment and result. It gives no confirmation of the review's substance or of reviews that took place elsewhere.
- Count skill, guide and external reference markers in recorded note fields once per field per category. These counts show explicit mentions. The logs provide no reliable record of what the agent read or used. The cohorts reflect different work and history coverage, so the sample does not establish causal savings or quality differences.

## Verification feedback

Read each cohort's `verificationFeedback` locally. Attempt numbers start at one in sorted checkpoint and history order. They are meaningful only within this snapshot. Each blocked verify, integration or series entry links to the next active entry of the same kind in that checkpoint. Series must have matching membership. A resume alone leaves recovery null. Several failures may share one recovery. Each subsequent attempt through recovery counts as one retry. Counts include unfinished work and post-delivery attempts.

When the cause is known, start the resume or back note following a blocked attempt with a label such as `[cause:timing] Controlled completion order exposed a race`. Use product, test, environment, timing, evidence, planning or scope. Conflicting or unsupported labels yield unknown. Without labels, failed scope checks suggest scope, failed preflight or frozen install suggests environment, and missing scenarios without failed steps suggest evidence. Other or conflicting signals remain unknown. Inspect `basis` before drawing conclusions. No raw note, task name, series key, timestamp or revision is exported.

Two distinct failure episodes with the same known cause produce a candidate check with example attempt numbers. A shared series key counts once for recurrence. Review the examples locally and reproduce the defect with a passing control before adopting a case. The collector never changes policy or tests.

An accepted result is a recorded delivery (pass with done status). Elapsed time spans start to delivery, including waits. Retry cost covers the current outer run time of retries through delivery, excluding diagnosis, initial failures and subsequent integration. Native workflows timestamp the start and JavaScript workflows timestamp completion. Use the placement that fits between adjacent events. If both placements fit a positive duration or neither fits, mark the interval missing. Ignore historical source and step durations, including reused steps. Union overlapping intervals across the cohort separately for each metric and divide by accepted results. This measures wall time in milliseconds per result, independent of token or CPU cost. A missing clock, missing runtime or retry ending after delivery leaves the affected average null. Both averages are null without deliveries. Inspect measuredRetryMs and measuredRetries alongside missingRetries and missingElapsed for partial coverage.
