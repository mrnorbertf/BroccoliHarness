## Context

A managed task starts from a known commit. The worktree may include later commits, staged edits and local files. The initiating checkout owns history and roadmap.

## Decisions

Use an allowlist for low-risk checks with full fallback. Quick feedback is advisory. Run focused checks against the same isolated candidate as verify. Bind reuse to the task, environment, revision and plan. Keep the CI entry point and require full success on the committed candidate before integration. Store optional step metadata without raw commands or environment data. The monitor uses a native disclosure and existing semantic tokens.

## Risks and rollback

Unknown inputs cost more by design. Local elapsed times vary by machine. Force full verification to bypass reuse. Restore the prior runner and policy together for rollback and reverify pending changes.
