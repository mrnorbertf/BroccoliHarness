---
name: broccoli-axum-development
description: Add or debug Axum 0.8 routes, extractors, Tower layers, errors, Utoipa schemas, and Router tests.
license: CC-BY-4.0
metadata:
  parent: axum-development
---

# HTTP with Axum and Tower

Check Cargo.lock, Router construction in `apps/backend/src`, and `openapi.json`. Record a request, success, and error before editing. Keep one domain operation.

- Use Axum 0.8 parameters like `/{id}`. Extract State, Path, and headers before the sole body consumer such as Json. Pass minimal state.
- Define a public error code and testable body. Keep SQL and provider details private. Test extractor rejection separately.
- Check Tower ordering on request and response. Match middleware scope to its purpose, including 404 when needed. Authorize before writes.
- Sync Utoipa paths, methods, schemas, and responses. On contract changes, generate with `cargo run --locked -- --openapi`, compare, check consumers, and update the snapshot.

Separate Router construction from the listener. With Tower util, test via `ServiceExt::oneshot` without a port. Record new test dependencies in dev-dependencies and Cargo.lock. Verify status, JSON, and meaningful headers on success, error, and unknown paths. Run `cargo test --workspace --locked`.

## Provenance

Adapted for Broccoli from [axum-development](https://github.com/sickn33/agentic-awesome-skills/blob/72acc7330fc34dfbb871d0cce2c20f55ba12e00c/skills/axum-development/SKILL.md) · ShianMike · [CC-BY-4.0](../../licenses/sickn33.md) · [CC BY 4.0 terms](https://creativecommons.org/licenses/by/4.0/).
