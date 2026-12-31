# Broccoli Platform

BroccoliHarness defines the development process. Broccoli Platform defines shared technical choices for products. BroccoliHarness 0.10.0 provides a working Web → HTTP → Rust slice and checks its contract. The rest of the catalog describes the target architecture. See the [ADRs](decisions.md) for decisions and when to revisit them.

## Rust-first standard

Use Rust for new product backend services, CLIs, internal tooling and quality gates. Keep web code, browser automation and platform-specific clients in their supported toolchains. Keep package scripts thin and implement check logic in Rust. The project owner must review and document any exception. See [ADR 005](decisions.md#adr-005-rust-first-projects).

Both full starter variants run a Rust integration test in the existing locked Cargo workspace suite. The generated project profile lists covered paths and extensions and explains per-file exceptions in `docs/rust-exceptions.tsv`. Review new roots, inline commands and unrecognized languages separately. Empty projects have no generated backend. For existing products, inventory the stack and measure coverage and cost before proposing a migration.

## Repository boundaries

| Owner | Contents | Updates |
| --- | --- | --- |
| BroccoliHarness | Routes, skills, stages and catalog in `.agents/`, agent roles in `.codex/agents/`, CLI, template, docs and evals in tests | Pin the version and verify generation in a clean directory |
| Broccoli Platform, planned separate repository | Frontend tokens, UI, admin and bridge. Backend core, auth and domain modules. AI runtime, tools, ingestion, retrieval and local inference. Infrastructure and testing | Publish versioned libraries with compatibility checks and migrations. Keep implementations in the product until extraction |
| Product | `apps/web`, `apps/backend`, optional `apps/native`, domain modules, runtime agents, infrastructure, linked changes and local harness | Maintain independent releases and lockfiles. Update shared dependencies in separately verified changes |

## Stack for new products

| Boundary | Starter slice | Add when the use case requires it |
| --- | --- | --- |
| Web | pnpm workspace, React, strict TypeScript, Vite, shadcn/ui over Base UI, Tailwind, tokens | TanStack Router, Query for server state, Zustand for client state, Table and Virtual, React Hook Form + Zod, [Lingui](#localization-with-lingui), Motion, Lucide, Storybook. Service Worker for PWA, Astro for public pages with SEO |
| Native | Shared web UI and schemas | Tauri 2 for Windows, macOS, Linux, Android and iOS. Swift/Kotlin for system features. SQLite on device, IndexedDB in browser, sync API with conflict resolution |
| Backend | Cargo workspace, Rust, Tokio, Axum, Serde | Tower, Garde, Reqwest, Tracing, Moka, Governor, WebSocket/SSE. Apalis with PostgreSQL for jobs, Lettre and MiniJinja for email, rusty-s3 for object storage, image for processing |
| Contract | Utoipa → OpenAPI, openapi.json snapshot, drift test and runtime health validation | Orval for application API clients, Scalar for docs and backward compatibility checks |
| Data and delivery | Local stateless smoke test | PostgreSQL + SQLx, migrations, pgvector for semantic search. Self-hosted Linux, Compose, Caddy, Gatus and Restic. See [delivery profiles](operations.md) |

Prefer existing platform modules, PostgreSQL features, open-source libraries, standalone open-source services and custom implementations, in that order. Before adding a dependency, record versions, compatibility, license and transitive restrictions, maintenance, documentation, maturity, resource costs, overlap and whether an agent can verify it independently. For a new process, measure load and document how to disable it. The catalog lists candidates pending this evaluation.

## Modules and dependencies

The machine-readable [direct dependency matrix](../.agents/modules.yaml) also determines integration order. The plan includes transitive dependencies and rejects explicit disabling of required modules. An empty list means no dependencies within the catalog. Check databases, providers and infrastructure separately.

| Group | Design and boundary | Check during integration |
| --- | --- | --- |
| auth, users, organizations, rbac | Rauthy via OIDC, one product session, PostgreSQL users and memberships, server-side permission checks | Other organization, revoked session, insufficient role |
| admin, audit, flags | React section shares the product session. The backend manages users, access, plans, jobs, AI, models, limits and integrations | Users cannot access operational consoles. Changes are audited and use the shared session |
| billing, subscriptions | Payment adapters, event log and limits | Webhook replay and reordering |
| storage, jobs, search | Local FS or S3, bounded background jobs, PostgreSQL FTS | Deletion, retry after failure and recovery |
| notifications, email, push, localization | PostgreSQL + SSE, SMTP, APNs/FCM, Lingui | Deduplication and recipient preferences |
| analytics, session_replay | Optional Umami. Evaluate replay and heatmaps separately before implementation | Consent, masking, opt-out and runtime overhead |
| offline, collaboration, video | Local copy and sync, Yjs/Yrs, optional LiveKit | Conflict, reconnect and room isolation |

## Localization with Lingui

Apply this standard when a product enables `localization`. The starter stays single-language. In `apps/web/lingui.config.ts`, declare the language used to write messages as `sourceLocale`, list supported locales including the source, and scan the web source and any shared UI packages. Keep one versioned PO catalog per locale at `apps/web/src/locales/{locale}/messages.po`. Configure the Lingui macro transform in development, tests and production. Generate compiled catalogs during the build.

### Write messages where they are used

Use [React macros](https://lingui.dev/ref/macro) for visible text, accessible names, validation and empty states. Prefer generated IDs. Add context for ambiguous words and a translator comment for unfamiliar placeholders. Reserve explicit, namespaced IDs for stable references such as `books.errors.limitReached`. Supply source copy and review existing translations when that copy changes.

```tsx
import { Plural, Trans } from "@lingui/react/macro"

export function Shelf({ name, count }: { name: string, count: number }) {
  return <section>
    <h2><Trans>Books saved by {name}</Trans></h2>
    <Plural value={count} one="# book" other="# books" />
  </section>
}
```

Keep each sentence intact so translators can reorder named values. Use ICU plural or select branches with an `other` case. Translators add categories required by each language. Format dates, numbers and currencies with `Intl` using the active locale and the product's time zone and currency. Preserve user content as entered.

Return stable error codes and typed parameters from the API. Map known codes to statically declared messages in the client. For example, map `BOOK_LIMIT_REACHED` to “You can save up to {limit} books” with appropriate plural forms. Resolve descriptors at render time so an open error changes language too. Show a localized generic error for unknown codes and malformed parameters. Keep server diagnostics out of the UI.

### Select and switch languages

Use the saved user choice, then browser preferences in order, then the source locale. For each preference try an exact supported tag followed by its supported base language. Use a fixed [catalog loader](https://lingui.dev/guides/dynamic-loading-catalogs) per supported locale. Bundle the source catalog for offline recovery. Activate the initial catalog before rendering through `I18nProvider`.

On a switch, load first and activate only the latest request. Update document `lang` and `dir` with the active locale and persist a successful explicit choice. If loading fails, keep the previous language and offer retry. On first load recover with the source catalog. Configure source fallback for missing messages and report missing IDs without interpolation values.

### Review and verify

Run `pnpm exec lingui extract --clean` from `apps/web` after editing copy. Review additions and removals, translate the PO files and commit them with the code. In product CI use the pinned [Lingui CLI](https://lingui.dev/ref/cli) to run these checks or their version equivalents.

1. Run `lingui check sync --clean` to catch stale catalogs.
2. Run `lingui check missing --mode catalog` for each shipped target locale with `--locale`. This catches untranslated entries before fallback. Run `lingui compile --strict` to check the resolved build.
3. Test switching with an open error, an unsupported locale, failed and out-of-order loads, and unknown error codes. Check accessible names and long translations at narrow widths. For Russian, verify the plural categories for 1 and 21 (one), 2 (few), and 5 and 11 (many).

## Product AI

Apply the [product agent standard](product-agents.md) and [interaction guide](product-agent-experience.md) to enabled scenarios. The [article example](product-agents.md#worked-scenario) defines observable behavior for the first pilot. The table below lists implementation targets.

A Bot carries messages, an Agent solves a task, a Tool calls one operation, a Workflow orders steps and a Skill supplies instructions. Product agents run with their own permissions, data and budget. Development roles in `.codex/agents` belong to the development environment.

| Modules | Target implementation | Acceptance |
| --- | --- | --- |
| providers, budget | Model Router uses rules and search before calling an LLM. Model choice follows accuracy, format and cost | Track tokens, cost, retries and cache hits per call, run and scenario. Check user, organization and product limits before the next call |
| agents, tools | Rig in Rust, agent registry and tool allowlist, versioned prompts, bounded context, structured output, streaming, cancellation, resume and confirmation | Timeout, step limit, permission denial and no duplicates. Jobs trigger runs on events. Tracing and PostgreSQL retain history and cost |
| telegram, mcp_client, mcp_server | Teloxide and rmcp for external connections and allowed operations. Treat external data as untrusted | One operation through UI, bot and MCP. Separate allowlists, limits and audit |
| content_ingestion, rag | Import → extraction (candidate Kreuzberg) → normalization → chunks → embeddings (FastEmbed or API) → FTS + pgvector → RRF → cited answer | Filter access before ranking. Check languages, context budget, changed-document reindexing, embedding and document versions and cascaded deletion |
| memory | Working context in RAM. Conversations, episodes and preferences in PostgreSQL. Semantic memory via RAG. Instructions and workflows in Git or a versioned database | Separate lifetimes, deletion and isolation from other users' data |
| local_ai, transcription | Shared Rust module, device adapters, scheduler, model manager, Compute Router and sync. Evaluate WASM/WebGPU for web | Verify [compute modes and permissions](decisions.md#adr-004-local-media-processing). Original media stays on device by default |

Evaluate tiktoken-rs, llama.cpp and ZeroClaw's channel and permission design in a prototype. Measure the need before adding separate vector databases, gateways or Python workers.

## First application pilot

Use a reading list app and a synthetic article for the first pilot. A user signs in, imports the article and repeats the import without creating a second copy. RAG cites the indexed source. An agent suggests a task, creates it once after confirmation and sends a notification. MCP returns the same task to its owner. Verify that another session sees neither the document nor the task. Deleting the article clears its index entries. Record cost and memory across the whole path.

For a team reading list, verify that only invited members can edit shared entries. For offline reading, edit the same entry on two devices and check how the app resolves conflicts after reconnection.

## Design rules

1. Name the user capability and the single module that owns its invariants and writes. Document each significant module's public interface, data and allowed dependencies.
2. Point dependencies from delivery and adapters toward application and domain. Domain owns rules and validated values. Application orchestrates use cases and transactions through ports. HTTP, CLI, IPC, providers and DB sit at the edges. Modules interact through public contracts. Enforce critical import rules in CI.
3. Stabilize the backend-to-client boundary. Name the canonical API artifact, generation command and drift check. Verify consumers, client versions, error statuses and retries. Pair client JSON types with runtime validation at trust boundaries.
4. Document the data lifecycle, including the source of truth, offline sync, deletion rights, retention and recovery. Set idempotency, limits and retry policy for jobs. For AI and media, record provenance, model and schema version, validate output and account for cost and permission for side effects.
5. Include a system diagram and one end-to-end path when a design changes processes, storage or trust boundaries. Show failure and recovery. Record decisions affecting multiple changes in ADRs and link them from `changes/ID/design.md`.

## Project profile

Keep the profile near `AGENTS.md` and architecture docs. In a new project, `broccoli.yaml` defines the target configuration and `docs/project-profile.md` records actual capabilities and exceptions.

| Field | Record |
| --- | --- |
| Ownership | Project and release owners, supported clients, main user scenarios |
| Architecture | Pinned stack, components, data owners and reasons for project-specific differences |
| Harness | Standard version, artifact rules, supported agent clients, routes, skills, graph scope and runbook |
| Environments | Local/desktop/LAN, VPS or AWS, test environment, data sensitivity and permissions |
| Commands | Equivalents for `setup`, `dev`, `check`, `check:ci` and `artifacts:validate`. Release, smoke, retention, backup and restore for applicable profiles |

The common commands may wrap existing npm, Cargo, Gradle or Make tasks. `setup` prepares a local environment with pinned dependencies. `dev` starts the minimal slice. `check` runs fast deterministic checks. `check:ci` covers integrations, builds and release artifacts required by the profile. `artifacts:validate` checks change documents and their Graphify links. For a public release, apply the [operations checks](operations.md).
