# __PRODUCT__ Profile

[broccoli.yaml](../broccoli.yaml) stores the target configuration. The [README](../README.md) covers commands and the tested starter scenario. Update this profile when choosing the first feature.

| Decision | Current state |
| --- | --- |
| Product and release owner | Unassigned |
| First user and useful outcome | Define before designing the first module |
| Success and failure criteria | Connection check and retry |
| Data, sensitivity, and storage | Synthetic response with no persistence |
| Implemented clients and API | Web and local Rust backend |
| Visual style, logo, icons, and landing page | [Sources and decisions](../DESIGN.md) |
| Operations | Local only. Before an external release, define SLOs, RPO/RTO, backup, and restore |
| Local exceptions and ADRs | None |
| Search | Graphify verifies linked change documents. Qualify wider source indexing separately |

## Rust policy

Write backend services, CLI programs, internal tools and quality gates in Rust. Use React and TypeScript for the web client and Playwright for browser checks. Keep platform-specific clients in their own toolchains.

Run `cargo test --workspace --locked`. The [policy test](../apps/backend/tests/rust_first.rs) checks these directories recursively, including during full CI.

| Responsibility | Paths |
| --- | --- |
| Backend and shared crates | `apps/backend`, `crates` |
| CLI | `apps/cli`, `cli` |
| Internal tools | `tools`, `scripts`, `xtask` |
| Quality gates | `quality`, `gates` |

The test flags these filename extensions regardless of case.

```text
js jsx mjs cjs ts tsx mts cts py rb php pl sh bash zsh ps1 go java kt swift c cc cpp cs scala lua ex exs
```

It skips nested `.git`, `node_modules` and `target` directories. Keep symlinks out of checked paths. Review inline commands, extensionless executables, other languages and new directories manually. Extend the test when adding a new layout.

For a necessary exception, obtain project owner review. Create `docs/rust-exceptions.tsv` with one row per existing file and no header. Separate the repository-relative path and reason with one literal tab. For example, if a vendor requires a Python adapter, a row could read

```text
tools/device.py	Vendor SDK only supports Python. Revisit when the Rust SDK ships.
```

Use forward slashes. Duplicate, stale, absolute, wildcard and traversal paths or missing reasons fail the check. Remove the row when the exception ends. Rerun the workspace tests after each change.

## Product agents

**Current state: off.** The starter has no running agent. When planning one, follow the [product agent standard](product-agents.md) and [interaction guide](product-agent-experience.md). Copy this record per scenario. Mark each capability off, planned or verified per client.

| Decision | Record before enabling |
| --- | --- |
| Outcome | User, entry point, selected object, result, owning module, manual baseline and success threshold |
| Interaction | Clients, surfaces, modes, channels, accessibility and behavior when unavailable |
| Access | Identity and workspace, permitted sources and tools, authority per operation, preview, expiry and revocation |
| Data | Memory scopes, temporary mode, retention, deletion, provenance, sharing and media consent |
| Execution | Model policy, fallback, call and cost limits, queue, trigger owner, cancellation, retry window and outcome lookup |
| Acceptance | Proposal, design, applicable UX plan, tests, evidence by client, known limits, owner and disable procedure |
