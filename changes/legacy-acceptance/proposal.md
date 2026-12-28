# Continue work after an upgrade

## Goal

Teams upgrading Broccoli can keep unfinished work and identify missing historical evidence without turning it into approval.

## Why

Earlier releases recorded fewer observations. One incompatible Done row currently stops unrelated project checks.

## Approach

Freeze the original checkpoints and planning rows once. Keep debt visible, dependent work gated, and require a fresh review when reopening.

### Scenario: Frozen debt never grants approval

An unchanged historical row permits unrelated work. Changing its text or checkpoint revokes the exception. A new failed claim still fails strict validation.
