## Context and goals

Research found identical starter code for plain, agents-only and full example profiles. The AI skill was suggested only for MCP. Deliver the complete design in standalone projects. Leave application code, provider registration, shared libraries and personal data outside this change.

## Decisions

1. Share the behavior contract, example and experience guide through the manifest. Use the project profile for product-specific choices and OpenSpec for actual operations. Keep internal research outside generated instructions. Each product implements its own capabilities.
2. Add ai to explicit scopes. Reuse the MCP selection branch once per stage. Older CLIs can use the skill directly until upgraded. No new configuration schema, dependencies or activation defaults.
3. Treat the article-to-task path as an acceptance example. Use server-controlled state, versioned permissions, bounded execution and authorized outcome lookup. Existing product tokens, focus and failure behavior govern UI.

## Risks and rollback

Stale relative links or accidental runtime activation can break standalone use. Check generated trees, stage selection and the existing health path. To roll back, restore the previous pinned harness and manifest together after finishing any workflows that use ai or preserve the new CLI until they close. No data migration.
