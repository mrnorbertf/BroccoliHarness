## Decision

Both AGENTS.md entry points apply the rule to every tool. The shared route guide and Playwright skill explain session selection. These files guide agent behavior. Machine permissions are managed separately.

The product Playwright configuration and harness monitor checks use headless Chromium explicitly. To show a product check, use --headed with the full Chromium build. Personal Chrome stays out of CI. Persistent test sign-in profiles remain outside the repository and routine tests.

## Verification and rollback

Compare both instruction files after generation. Run two sessions on one origin and verify that their cookies and localStorage remain separate using synthetic data. Run check:ci headlessly. Roll back the instructions, configuration, and tests together. Schemas, modules, and user profiles are outside scope.
