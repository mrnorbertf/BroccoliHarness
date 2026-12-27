## Why

Collecting anonymous counts currently requires exporting in each project and tracking slot numbers across repeated manual imports.

## What Changes

- Let the harness remember selected local project roots and stable numeric slots.
- Collect from every connection in one command and report failures independently.

## Capabilities

### Modified Capabilities

- `workflow-feedback` adds opt-in collection from local checkouts.

## Impact

The harness CLI owns registration. Generated projects keep their existing commands, journal format and standalone operation.
