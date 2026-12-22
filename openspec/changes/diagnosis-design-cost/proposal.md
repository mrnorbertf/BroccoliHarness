## Why

Repeated planning context consumes tokens. A controlled model choice lets us measure the cost of diagnosis and design while preserving independent acceptance.

## What Changes

- Offer Sol for two read-only stages and pass scoped evidence between owners.
- Compare matched trials using each session's actual model and usage.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `adaptive-workflows` supports an explicit planning model and compact handoffs.
- `plain-evaluation` compares mixed-model trials with the plain baseline.

## Impact

Adaptive CLI, generated projects, live evaluation and comparison reports. No product migration or permission changes.
