# Verification plan lifecycle

[Proposal](proposal.md)

On entry to implementation, record a verificationPlan with criteria, groups and reason. Use approved scenario titles and optional Fixture and Evidence bullets from the same validated Markdown. For unnamed tasks use the task goal and the ordinary check result. Predict groups from adaptive file hints. Use full when no prediction is possible.

During each verification, compare the actual selected groups against that original plan and record a checkChanges object on the event. Record full as one selection, including forced runs. Show selection changes separately from the evidence for each criterion. Preserve the original baseline across retries. Refresh after approval of revised criteria. Old checkpoints without a plan continue to verify.

Both CLI implementations share the checkpoint format. These fields are advisory. They never select, skip or satisfy a gate. Rolling back leaves optional fields in existing local checkpoints.
