---
name: broccoli-rust-async-patterns
description: Write or review Tokio tasks, async I/O, locks, concurrency, timeouts, and shutdown.
license: MIT
metadata:
  parent: rust-async-patterns
---

# Async Rust and Tokio

Trace one request. Identify who waits, who finishes work on cancellation, and whether a disconnected request can still write. Check Tokio features in Cargo.toml.

1. Use the current task for coupled work. For independent tasks, assign ownership of the handle and handle both join and operation errors.
2. Release guards before network awaits. For prolonged exclusive work, consider a single owner and bounded queue. Define behavior at capacity.
3. Move blocking I/O and heavy CPU work away from async handlers. Limit concurrency and input size. A timeout alone cannot confirm side-effect cancellation.
4. Give retries an overall deadline and idempotency key. On shutdown, stop admission and drain or record recovery steps. Use the configured jobs module for durable work.

Use a channel or barrier to order Tokio test steps. Reproduce cancellation before a write and retry after it. Verify the outcome and count side effects. Enable only required Tokio features.

## Provenance

Adapted for Broccoli from [rust-async-patterns](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/plugins/systems-programming/skills/rust-async-patterns/SKILL.md) · Seth Hobson · [MIT](../../licenses/wshobson.md).
