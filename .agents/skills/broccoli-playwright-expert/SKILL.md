---
name: broccoli-playwright-expert
description: Write and debug Playwright E2E tests for real Axum services, network failures, keyboard use, and flakiness.
license: MIT
metadata:
  parent: playwright-expert
---

# Playwright acceptance

Choose the [browser mode](../../CONTEXT.md#agent-browser). Default to headless Chromium and the Playwright Test `page` fixture. Use separate `browser.newContext()` sessions and close them in `finally`.

Read `playwright.config.ts` and the closest `e2e/` test. The starter launches Vite and Axum on 5173 and 3100. Free those ports without stopping unrelated processes.

1. Start with a clean context and independent fixtures. Locate headings, actions, and status by accessible role and name. Scope ambiguous matches to the relevant form or dialog.
2. Intercept exactly one `/api/health` request. Verify visible failure and availability, retry by keyboard, then check the real server response. Test invalid JSON separately.
3. Use retrying assertions on visible behavior. Share page objects when several tests reuse behavior.
4. For flakes, keep the first failure. Inspect traces, requests, and DOM on synthetic data. Diagnose before adding retries.

Run `pnpm exec playwright test e2e/health.spec.ts` or the changed test from the product root. Use `--trace on` to diagnose. Keep private traces out of reports. Record steps, results, commands, and which requests were stubbed or real.

## Provenance

Adapted for Broccoli from [playwright-expert](https://github.com/Jeffallan/claude-skills/blob/3ec73623cbee63121b9d5717ada358ca2d50889c/plugin/skills/playwright-expert/SKILL.md) · Jeffallan · [MIT](../../licenses/Jeffallan.md).
