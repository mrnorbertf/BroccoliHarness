# Adopt an npm project

Keep the generated Broccoli workflow modules unchanged. Name the product's checks in the root `package.json` and preserve its lockfile, architecture rules, and CI. The generated Rust and pnpm profile remains the default. Use npm for an adopted Node project by pinning an exact version in `packageManager`. The npm preflight checks Node and the npm pin. Put any additional toolchain requirements in a product check.

```json
{
  "packageManager": "npm@11.16.0",
  "scripts": {
    "check": "node .agents/scripts/preflight.mjs --run check:project",
    "check:project": "node .agents/scripts/check-runner.mjs product check",
    "check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
    "check:ci:project": "node .agents/scripts/check-runner.mjs product ci"
  },
  "broccoliChecks": {
    "check": [[["lint", "test"]]],
    "ci": [[["lint"], ["test"]], [["build", "test:e2e"]]],
    "focused": { "web": ["web:check", "web:build"], "browser": ["build", "test:e2e"] },
    "quick": { "web": ["web:check"] },
    "reporters": { "test": "vitest", "test:e2e": "playwright" },
    "requireUnset": ["ONLY_TEST_FILE"]
  }
}
```

Merge the example with the existing scripts. Define each referenced script and provide `spec:validate`, `roadmap`, `workflow`, and `plan`. For each of `check` and `ci`, the outer array holds ordered batches. Each batch contains parallel lanes. Each lane runs named npm scripts in order. The example runs lint and tests concurrently in CI, waits for both, then builds and runs browser tests. The CI list stands on its own. Include every mandatory check there once. The runner adds OpenSpec, roadmap and applicable Markdown checks automatically. Never include a script that starts the check runner recursively.

Focused and quick groups list ordered scripts. Keep builds ahead of integrated browser checks. The optional reporters forward scenario collection flags to Vitest or Playwright. The optional `requireUnset` list rejects partial-suite overrides during CI. Missing groups and unknown scripts fail closed. Candidate verification runs `npm ci` in the isolated checkout and checks full evidence against the baseline inventory when available.

Use `npm run workflow --` in place of `pnpm workflow` and `npm run roadmap --` in place of `pnpm roadmap`. Keep arguments after the separator. Validate the installed profile with `npm run preflight`, `npm run workflow -- check`, and `npm run roadmap -- check`. Exercise failure, recovery and frozen installation in a disposable checkout before switching live tasks.
