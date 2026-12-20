# BroccoliHarness roadmap

Create standalone projects reliably and verify changes from request to acceptance. The [platform plan](docs/platform.md#next-steps) sets the direction and pilot criteria. Work in another repository requires a separate request from its owner.

[Roadmap rules](.agents/skills/broccoli-roadmap/SKILL.md) · `pnpm roadmap next`

## Now

## Next

- `pilot-workflow` Try the workflow in a pilot. Compare cold starts and resumption with the original process.

## Later

- `pilot-reading-list` (after pilot-workflow) Test the [first application scenario](docs/architecture.md#first-application-pilot) including permissions, retries and deletion.
- `shared-libraries` Extract shared libraries once a second consumer and a compatibility test are confirmed.
- `delivery-rehearsal` Measure the standard profile in a temporary environment and test recovery and rollback.

## Ideas

## Done

- `anonymize-examples` Use synthetic examples throughout the harness and verify a clean generated project. · pnpm check:ci ✓ 2026-12-20
- `product-agent-guidance` Ship the [product agent standard](docs/product-agents.md) and verify AI guidance with and without MCP in a generated project. · pnpm check:ci ✓ 2026-12-20
- `visual-readme` Explain setup, workflow and checks with accessible diagrams and animation in [README](README.md). · pnpm check:ci ✓ 2026-12-20
- `agent-models` Set [models and reasoning levels](docs/agent-models.md) for nine roles, document the calculation and check generation. · pnpm check:ci ✓ 2026-12-20
- `integrate-creative-skills` Integrate three [creative skills](docs/skills.md#documentation-landing-pages-and-dashboards) and check scope selection and project generation. · pnpm check:ci ✓ 2026-12-20
- `stabilize-harness` Resolve 0.3.0 audit findings and recheck the standard and product. · pnpm check:ci ✓ 2026-12-20
- `broccoli-roadmap` Maintain the roadmap by default here and in every new project. Check clean generation, handoff and reopening. · pnpm check:ci ✓ 2026-12-20
- `integrate-agent-roles` Nine roles, source checks and stage assignments. [Guide](docs/harness.md#role-assignments)
- `integrate-stack-skills` Twelve adapted skills with provenance checks. [Catalog](docs/skills.md)
- `isolate-agent-browser` Run checks in isolated Chromium. [Rules](.agents/CONTEXT.md#agent-browser)
- `suggest-design` Select and adapt a guide to a scenario. [Examples](docs/design.md)
