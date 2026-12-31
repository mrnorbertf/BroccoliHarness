# BroccoliHarness 0.9.5

## Goal

Ship the accepted modular checks, affected tests, focused series, browser budget and async review improvements through GitHub Releases.

## Why

Existing installations need a tested update path to the latest main revision.

## Approach

Verify all changes through async state review. Test a fresh offline installation and an upgrade from 0.9.4. Publish the CLI, source archive, dependency inventory and checksums from one verified revision.

### Scenario: Preserve workflow resume

- Fixture: A 0.9.0 checkout with a blocked workflow and a separate ineligible version.
- Evidence: Preview writes nothing. Explicit resume upgrades to 0.9.5 and preserves checkpoint bytes. Ineligible upgrades reject the flag before writing.
