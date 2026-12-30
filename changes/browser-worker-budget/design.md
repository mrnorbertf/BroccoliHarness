# Browser capture budget

[Proposal](proposal.md) · [Journey](ux.md)

Parse BROCCOLI_UI_WORKERS in the capture entry point before removing evidence. Allow exactly 1 or 2 and default to 2. Schedule bounded groups of viewport jobs. Each job retains its context cleanup, focus, overflow, RGB comparison and failure records. Do not retry silently. Existing callers and evidence schemas stay unchanged.

Use React server rendering in the starter Vitest suite to check the product title, button and status without a DOM. Keep the browser journey for pending, failure and keyboard retry. No API or dependency changes. Unset the variable to restore the default.

Compare six alternating 390 and 1280 px journeys per batch on a local build. Measure a fresh browser and then a second batch in the same process. Reject leaks, retries or failures. Require at least 10% faster warm parallel runs and lower serial peak RSS. Confirm the limit with instrumented jobs and real captures.
