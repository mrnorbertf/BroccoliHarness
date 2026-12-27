## Why

Projects can detect recurring workflow friction but maintainers cannot compare outcomes without reading private local records.

## What Changes

- Export an anonymous, versioned JSON snapshot on request.
- Import a complete snapshot under a receiver-local slot and rank recurring signals across slots in report and review.

## Capabilities

### Modified Capabilities

- `workflow-feedback` adds explicit offline transfer and separate imported statistics.

## Impact

The shared feedback command, generator manifest, guidance and tests change. Existing logs stay local and require no migration. No network service or automatic transfer is added.
