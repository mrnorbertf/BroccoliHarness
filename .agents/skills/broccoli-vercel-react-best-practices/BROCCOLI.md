# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# React performance

Define the action and measurable symptom. Record scenario, data size, build mode, and baseline. Apply SPA guidance and use Next.js server guidance only in projects with that stack.

1. Check the network graph. Start independent requests together and preserve dependencies. Use one owner for repeated reads. When using TanStack Query, align query keys and freshness with the router.
2. Check slow responses. Prevent stale requests from overwriting fresh results and retries from duplicating writes.
3. Derive values during render. Avoid effects that synchronize duplicate state. Subscribe to the data each component uses. Memoize measured costs.
4. For slow startup, check static imports of large optional components. Compare `pnpm --filter web build` before and after.

Repeat on the same data. Report request count, timing or size, and loading, failure, and retry behavior. Label unmeasured ideas as hypotheses.


License and attribution are retained in the [source notice](../../licenses/vercel-labs.md).

[Original entry](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-best-practices/SKILL.md)

Resolve relocated resources through manifest.json links, keyed by source file and original target. Local paths start at this package root. Remote links are optional references.
