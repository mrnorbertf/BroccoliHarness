# Module impact selection

[Proposal](proposal.md)

Both runners accept `check-runner product affected <commit>`. The root package owns `broccoliImpact`, keyed by existing test module slugs. Entries contain nonempty `paths` arrays of exact files or trailing-slash directories, plus `dependsOn` arrays of providers. Require the map and registered CI modules to agree. Match every owner and traverse reverse dependencies once per module. Explain paths and consumer edges. Filter the original lanes to retain ordering, reporters and fixture cleanup.

Compare committed, staged, unstaged and untracked paths against an ancestor. Keep deletions and both sides of moves. Empty or uncertain comparisons, merges, changed manifests, lockfiles or profiles, invalid maps and unknown paths select the actual npm CI or pnpm check plus CI inventory. Invalid full inventories and failed tests stay failed. Only planning can fall back. Recompute selection on retry.

Compare both runtimes with full runs on the same inputs. Record elapsed time and missed failures for local edits, contract changes, deletions and an indirect failure. Existing workflows and APIs stay unchanged. Remove the map or run full CI to disable narrowing.
