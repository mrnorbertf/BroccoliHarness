# Technical design

[Proposal](proposal.md)

## Integration

Add a native workflow command for 2–32 distinct managed tasks. Lock checkpoints in sorted order and compose in argument order. Reuse single-merge acceptance, registration, cleanliness and revision checks. Require the original common baseline at HEAD and allow only unstaged roadmap bookkeeping in the initiating checkout.

Compose merge commits retaining both parents in a temporary detached worktree. Discard the temporary worktree on conflict or verification failure. Run forced isolated integration using one invocation-local Batch. Share successful raw checks under the existing evidence checksum and input contract. Evaluate each task's own scenarios and store integration history against the combined SHA. A series failure leaves individual delivery intact.

Recheck the base, roadmap, task tips and candidate before a single fast-forward. Then run existing cleanup for each member. After an interruption inspect ancestry before retrying cleanup. No automatic reset after a successful fast-forward.

## Compatibility and checks

Keep checkpoint version 1 and existing merge and batch syntax. Older runners cannot dispatch series. Roll back by using single-task merge. Use generated project fixtures to count full runs, verify both ancestors and cleanup, inject a combined failure, and reject a stale revision. Run full harness CI before delivery.
