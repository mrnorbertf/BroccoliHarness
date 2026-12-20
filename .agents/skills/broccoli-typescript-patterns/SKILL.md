---
name: broccoli-typescript-patterns
description: Validate inputs in strict TypeScript, narrow types, model errors, and check Rust client contracts.
license: MIT
metadata:
  parent: typescript-patterns
---

# Strict TypeScript

Find the type source and real input. For HTTP, check openapi.json and its handler. If Orval is installed, change the schema and regenerate the client.

1. Accept fetch, IPC, and storage inputs as unknown. Check null, shape, field types, and relevant values. Use a type guard for small responses or the existing validator for shared schemas.
2. Distinguish transport failure, bad status, and incompatible data. Use a discriminated union when flags allow impossible request states.
3. Define absent fields and explicit null. Expose mismatches without any, double casts, or non-null assertions.
4. Test valid data, missing required fields, wrong types, foreign product, and unknown fields per compatibility rules.

Keep parsing separate from React in `apps/web`. Run `pnpm --filter web check` from the product root. On failure, isolate TypeScript, Biome, and Vitest results.

## Provenance

Adapted for Broccoli from [typescript-patterns](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/typescript-patterns/SKILL.md) · Affaan Mustafa · [MIT](../../licenses/affaan-m.md).
