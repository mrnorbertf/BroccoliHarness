# BroccoliHarness 0.10.0

## Goal

Ship the complete skill packages, design intake, catalog, review controls and verification feedback through GitHub Releases.

## Why

Existing installations need a tested update path to the latest main revision.

## Approach

Verify all changes through skill and design delivery. Test a fresh offline installation and an upgrade from 0.9.5. Publish the CLI, source archive, dependency inventory and checksums from one verified revision.

### Scenario: Preserve workflow resume

- Fixture: A 0.9.0 checkout with a blocked workflow and a separate ineligible version.
- Evidence: Preview writes nothing. Explicit resume upgrades to 0.10.0 and preserves checkpoint bytes. Ineligible upgrades reject the flag before writing.
