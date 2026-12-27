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
