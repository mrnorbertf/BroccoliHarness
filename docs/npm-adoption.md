# Adopt an npm project

Keep the generated Broccoli workflow modules unchanged. List the product's checks in `.broccoli/checks.json`. Keep script definitions in the root `package.json` and preserve its lockfile, architecture rules, and CI. The generated Rust and pnpm profile remains the default. Use npm for an adopted Node project by pinning an exact version in `packageManager`. The npm preflight checks Node and the npm pin. Put any additional toolchain requirements in a product check.

```json
{
  "packageManager": "npm@11.16.0",
  "scripts": {
    "artifacts": "node .agents/scripts/artifacts.mjs",
    "artifacts:validate": "node .agents/scripts/artifacts.mjs validate",
    "check": "node .agents/scripts/preflight.mjs --run check:project",
    "check:project": "node .agents/scripts/check-runner.mjs product check",
    "check:ci": "node .agents/scripts/preflight.mjs --run check:ci:project",
    "check:ci:project": "node .agents/scripts/check-runner.mjs product ci"
  }
}
```

Create `.broccoli/checks.json` with the following structure. To migrate a 0.6 project, move the value of `broccoliChecks` here unchanged and remove the key from the manifest in the same commit. The npm runner accepts the legacy key only when the file is absent. Having both sources fails validation.

```json
{
  "check": [[["lint", "test"]]],
  "ci": [[["lint"], ["test"]], [["build", "test:e2e"]]],
  "focused": { "web": ["web:check", "web:build"], "browser": ["build", "test:e2e"] },
  "quick": { "web": ["web:check"] },
  "reporters": { "test": "vitest", "test:e2e": "playwright" },
  "requireUnset": ["ONLY_TEST_FILE"]
}
```

Merge the example with the existing scripts. Define each referenced script and provide `artifacts:validate`, `roadmap`, `workflow`, and `plan`. For each of `check` and `ci`, the outer array holds ordered batches. Each batch contains parallel lanes. Each lane runs named npm scripts in order. The example runs lint and tests concurrently in CI, waits for both, then builds and runs browser tests. The CI list stands on its own. Include every mandatory check there once. The runner adds artifact validation, roadmap and applicable Markdown checks automatically. Never include a script that starts the check runner recursively.

Focused and quick groups list ordered scripts. Keep builds ahead of integrated browser checks. The optional reporters forward scenario collection flags to Vitest or Playwright. The optional `requireUnset` list rejects partial-suite overrides during CI. Missing groups and unknown scripts fail closed. Candidate verification runs `npm ci` in the isolated checkout and checks full evidence against the union of the baseline and candidate inventories. Removing a required script from the candidate profile cannot make its missing result pass. Keep the original gate active while introducing a replacement.

Run `uv tool install graphifyy==0.8.25` in development and CI. Keep the executable on PATH. Follow the [artifact guide](artifacts.md) with `npm run artifacts -- init ID`, `npm run artifacts:validate` and `npm run artifacts -- graph ID`.

Use `npm run workflow --` in place of `pnpm workflow` and `npm run roadmap --` in place of `pnpm roadmap`. Keep arguments after the separator. Validate the installed profile with `npm run preflight`, `npm run workflow -- check`, and `npm run roadmap -- check`. Exercise failure, recovery and frozen installation in a disposable checkout before switching live tasks.

## Extend generated pnpm checks

For generated pnpm products, use flat lists in `.broccoli/checks.json`. Define each command in the root manifest under `scripts` before naming it here.

```json
{
  "check": ["lint:domain"],
  "ci": ["test:integration"]
}
```

The runner appends each list in order after the corresponding built-in checks. Full CI runs both phases, so list each extra script only once. Omit an unused phase. Omitting the file keeps the built-in inventory. Run `pnpm workflow check` to validate the configuration and `pnpm check:ci` to exercise the gates.

Both formats accept lowercase script names beginning with a letter and containing letters, digits, hyphens and colons. Supply script names only. Check definitions run with the project's permissions, so review new commands and their transitive dependencies before running them.
