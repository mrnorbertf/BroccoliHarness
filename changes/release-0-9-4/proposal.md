# BroccoliHarness 0.9.4

## Goal

Ship the accepted cleanup, preflight and verification planning improvements through GitHub Releases.

## Why

Existing installations need a tested update path to the latest main revision.

## Approach

Verify the patch before integrating modular checks. Test a fresh offline installation and an upgrade from 0.9.3. Publish the CLI, source archive, dependency inventory and checksums from one verified revision.

### Scenario: Preserve workflow resume

- Fixture: A 0.9.0 checkout with a blocked workflow and a separate ineligible version.
- Evidence: Preview writes nothing. Explicit resume upgrades to 0.9.4 and preserves checkpoint bytes. Ineligible upgrades reject the flag before writing.
