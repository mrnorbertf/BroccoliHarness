## Decisions

The lead owns the checkpoint and delivery in the initiating checkout. Verification creates a detached temporary worktree for a committed root, materializes the actual candidate, checks the captured revision and runs the frozen install and CI there. Store only verification metadata and use the original private evidence directory. Keep a successful check tied to the exact verified revision. Reject stale delivery, changed verification inputs, setup errors or a failed CI run. A repository before its first commit or a non-Git directory keeps in-place verification.

Run the toolchain preflight before expensive work. Reuse an installed user Cargo toolchain for child processes without editing the shell profile. Distinguish environment problems from a failed test. Keep explicit feedback compatible with single-line notes and add cause and proposed action for structured lessons. Prompt agents on relevant transitions. Never infer a cause from a failed command alone.

Keep one managed branch per task. Validate the worktree registration, local base ref and committed ancestry before non-forced removal. A separate explicit fast-forward command can integrate a verified commit. Sweep completed tasks at start, status or cleanup to cover external merges without installing hooks. Preserve dirty copies, private ignored files, checkpoints, reports and branches.

## Risks and rollback

Never mutate the source index, silently retry failed isolation in the source or delete an unrelated worktree. Isolated tests need their own installed dependencies. Avoid recursive workflow invocation. Existing checkpoints and logs remain readable and older agents can use existing commands. Reverting the shared scripts and package changes restores the previous verification strategy.
