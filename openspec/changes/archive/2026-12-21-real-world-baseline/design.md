## Context

Local workflow logs contain timestamped checkpoints and occasional structured verification timing. They do not measure agent attention or command invocation time.

## Decisions

Emit fixed aggregate fields per input cohort. Partition closed intervals into blocked time, recorded verification time attributed to the gap ending at verification, and other elapsed time. Record coverage, missing inputs and reported timing separately. Keep the CLI harness-only.
