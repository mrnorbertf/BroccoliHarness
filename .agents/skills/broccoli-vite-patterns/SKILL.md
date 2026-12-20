---
name: broccoli-vite-patterns
description: Configure or debug Vite for Broccoli's React SPA, proxy, client environment, HMR, and bundle size.
license: MIT
metadata:
  parent: vite-patterns
---

# Vite build

Check Vite and Tailwind in pnpm-lock.yaml. Read `apps/web/vite.config.ts`, entry HTML, and `playwright.config.ts`. Reproduce in the affected mode.

- For development, check port, strictPort, and relative `/api` proxy to Axum. Defaults are 5173 and 3100. Sync server commands and E2E when changing addresses.
- For production, identify who serves static files, routes `/api`, and handles deep links. Test Caddy separately from the dev proxy.
- Limit VITE_* variables to public values. Keep process environment private. Verify the bundle with a synthetic marker.
- Compare equivalent bundles and import paths for size regressions. Split large optional branches based on measurements. Keep Tailwind and workspace integration.

Run `pnpm --filter web build` and `pnpm exec playwright test` with free ports. Record mode and actual request address.

## Provenance

Adapted for Broccoli from [vite-patterns](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/vite-patterns/SKILL.md) · Affaan Mustafa · [MIT](../../licenses/affaan-m.md).
