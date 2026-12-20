---
name: broccoli-vercel-react-best-practices
description: Diagnose redundant requests, renders, and heavy imports in the Vite React SPA.
license: MIT
metadata:
  parent: vercel-react-best-practices
---

# React performance

Define the action and measurable symptom. Record scenario, data size, build mode, and baseline. Apply SPA guidance and use Next.js server guidance only in projects with that stack.

1. Check the network graph. Start independent requests together and preserve dependencies. Use one owner for repeated reads. When using TanStack Query, align query keys and freshness with the router.
2. Check slow responses. Prevent stale requests from overwriting fresh results and retries from duplicating writes.
3. Derive values during render. Avoid effects that synchronize duplicate state. Subscribe to the data each component uses. Memoize measured costs.
4. For slow startup, check static imports of large optional components. Compare `pnpm --filter web build` before and after.

Repeat on the same data. Report request count, timing or size, and loading, failure, and retry behavior. Label unmeasured ideas as hypotheses.

## Provenance

Adapted for Broccoli from [vercel-react-best-practices](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-best-practices/SKILL.md) · Vercel Engineering · [MIT](../../licenses/vercel-labs.md).
