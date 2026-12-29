[Proposal](proposal.md)

The [native workflow](../../.agents/cli/src/worktree.rs) and [JavaScript fallback](../../.agents/scripts/task-worktree.mjs) check ownership, branch, status and ancestry before moving ignored root evidence into a unique local archive. Reject other private files and nested task trees. Recheck cleanliness before Git removal. A failed move leaves the data in either the named archive or the checkout for retry. Keep rollback strict and require current acceptance before merge.

Exercise the boundary with temporary repositories and an optional local post-merge hook. Compare previous task edits with modern implementations and preserve snapshots before retiring them. Restore the [localization standard](../../docs/architecture.md) without replacing current platform choices.
