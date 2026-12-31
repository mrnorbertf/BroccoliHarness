# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# Playwright acceptance

Choose the [browser mode](../../CONTEXT.md#agent-browser). Default to headless Chromium and the Playwright Test `page` fixture. Use separate `browser.newContext()` sessions and close them in `finally`.

Read `playwright.config.ts` and the closest `e2e/` test. The starter launches Vite and Axum on 5173 and 3100. Free those ports without stopping unrelated processes.

1. Start with a clean context and independent fixtures. Locate headings, actions, and status by accessible role and name. Scope ambiguous matches to the relevant form or dialog.
2. Intercept exactly one `/api/health` request. Verify visible failure and availability, retry by keyboard, then check the real server response. Test invalid JSON separately.
3. Use retrying assertions on visible behavior. Share page objects when several tests reuse behavior.
4. For flakes, keep the first failure. Inspect traces, requests, and DOM on synthetic data. Diagnose before adding retries.

Run `pnpm exec playwright test e2e/health.spec.ts` or the changed test from the product root. Use `--trace on` to diagnose. Keep private traces out of reports. Record steps, results, commands, and which requests were stubbed or real.

For the [workflow report](../../../docs/harness.md#workflow-reports), call `captureStep` from the generated `e2e/evidence.ts` after each material assertion on a synthetic page. Use an ordered, unique key per scenario, viewport and step. Record the action, expected outcome and observation, including whether the service was simulated. Check the rendered PNGs before handoff.


License and attribution are retained in the [source notice](../../licenses/Jeffallan.md).

[Original entry](https://github.com/Jeffallan/claude-skills/blob/3ec73623cbee63121b9d5717ada358ca2d50889c/plugin/skills/playwright-expert/SKILL.md)
