# Design

The matched cohort accepts `--team-precheck` only with `--recover --criteria --probe`. The runner applies the policy to Team before dispatching its first verification assignment. For a green candidate, the runner uses the trusted probe for known criterion gaps once and binds the results to the same candidate revision. Missing or invalid results leave gaps for the normal verification and recovery path. Collecting supplemental evidence does not create a recovery attempt. Verification, stage ownership, independent review and delivery gates still apply. Solo and Auto keep their reactive evidence collection.

Aggregate recorded session effort once per session under the stage and role where it was incurred. Report time, tokens and credits separately and represent unavailable measurements as unknown. Keep hidden verdicts out of agent-facing inputs.
