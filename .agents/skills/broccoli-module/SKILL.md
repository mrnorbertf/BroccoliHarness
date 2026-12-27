---
name: broccoli-module
description: Add a module, endpoint, or adapter to Broccoli with tests and dependency boundaries.
---

# Add a module

Read the [catalog](../../modules.yaml) and [architecture](../../../docs/architecture.md). Identify the data owner and published library, then check version, license, and operations. Record catalog modules in the profile specified by `.broccoli/config.yaml` (default `broccoli.yaml`) and run `pnpm plan`. Describe a local module's public boundary in the profile.

Use [Rust domain logic](../broccoli-rust-patterns/SKILL.md), [Axum](../broccoli-axum-development/SKILL.md), and [TypeScript input validation](../broccoli-typescript-patterns/SKILL.md) at their respective boundaries.

Start with the first scenario. Add a public operation, input types, errors, and a domain invariant test in apps/backend/src. Separate the HTTP adapter, register the route and Utoipa schema, and review the openapi.json diff. Connect the client through the public contract. Version storage migrations and test retry, failure, and compatibility.

Connect the same operation to a bot or MCP when needed. Check cross-tenant access, retries, and disabled modules. Report affected surfaces and evidence through feature.
