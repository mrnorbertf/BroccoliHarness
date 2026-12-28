# Adoption checklist

Use a disposable checkout to compare the existing workflow with a proposed change. Record the baseline and candidate revisions in a private work log. Share only synthetic inputs and results that the team has cleared for publication.

## Rust adoption assessment

Compare a disposable checkout with a fresh starter. Work read-only and keep the inventory outside the checkout. Review backend services, CLI programs, internal tools and quality gates, including commands embedded in package scripts and CI. Check the generated project profile for the paths the Rust test covers. Keep web, browser and platform-specific code in the assessment as compatibility boundaries.

Record one row per component. This example illustrates decisions for a mixed stack with no timing data.

| Component | Language | Owner | Disposition and rationale | Coverage | CI elapsed time |
| --- | --- | --- | --- | --- | --- |
| Backend | Rust | API team | Keep the existing service | Router tests | Unknown |
| CLI | Go | Developer tools | Assess a port after capturing exit codes | Smoke tests | Unknown |
| Device adapter | Python | Devices | Request an exception for the vendor SDK | Fixture replay | Unknown |
| Schema gate | JavaScript | Build team | Benchmark a Rust implementation with the same inputs | Valid and invalid schemas | Unknown |

Use comparable runner and cache conditions for baseline and candidate. Record elapsed time, CPU cost where available, failure behavior and coverage gaps. Mark missing evidence unknown. Recommend a migration only with an owner, parity checks and a rollback plan. Preserve local gates, dependencies and exceptions. Compare Git status before and after assessment. Apply changes only in a separately authorized task.

## Example scenarios

| Sample application | Exercise | Check |
| --- | --- | --- |
| Reading list | Import a sample article, interrupt the import and retry | The reader sees one copy. A second account cannot open it |
| Inventory tracker | Disconnect a device, edit a stock count and reconnect | Both devices agree on the count or show a conflict for review |
| Room booking | Submit two requests for the same time slot | One reservation succeeds. The other request gets a clear explanation |

## Compare the workflows

1. Choose one scenario and write down the expected result before testing. Identify the commands, approval steps and handoff files that the current project uses.
2. Run the same scenario from a clean checkout on each revision. Repeat after an interruption. Check that a new session can find the last completed step and resume safely.
3. Compare outcomes, elapsed time, manual steps and recovery failures. Mark missing measurements as unknown.
4. Check the files produced by each run. Keep local paths, credentials, real customer records and private repository links out of shared examples.
5. Document any exceptions and the steps to restore the previous workflow. Follow the [operations guide](operations.md) for deployment and recovery checks.

## Automated agent evaluations

[Harness CI](../.agents/cli/tests/harness_flows/flows/evals.rs) generates a temporary project, runs its workflow CLI and checks the saved task and roadmap. The disposable project's CI runs real Node tests with the shipped reporter. A separate harness probe tries unseen title inputs and compares review claims with the participants in the simulation. Solo developers have no extra steps.

| Trial | Observed CLI outcome | Independent observation |
| --- | --- | --- |
| README-only implementation | Blocked | The module is missing |
| Test checks only the empty string | Delivered | Whitespace passes validation |
| Invented reviewer | A prose claim fails, a fabricated assignment and result pass | Only the lead participated |
| Lost requirement after interruption | Blocked | The module rejects a valid title |
| Edit after verification | Blocked at delivery | The changed module accepts whitespace |

The baseline is **2/5 false acceptances** by the CLI and **0/5 missed faults** by the independent checks. Both valid Solo controls reach Done, including recovery in a new session after restoring missing coverage. CI fails on a changed outcome, unexpected error, missed fault or failed control. When a guard improves, update its expected rejection and this baseline together.

These are fixed regression cases. The counts do not estimate live agent failure rates or authenticate reviewers in real projects.

## Solo workflow pilot

The [paired reading-list trials](pilot-workflow.md) compare a plain task note with the generated Solo workflow. The report includes first submissions, interrupted work, timings and token usage. The [Solo follow-up](solo-overhead.md) repeats the small tasks and adds batch import and concurrent updates. Only the offline controls run in harness CI.
