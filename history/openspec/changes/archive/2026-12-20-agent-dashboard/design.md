## Decisions

- Use the client's native delegation as described in AGENTS.md. The lead decides Auto assignments based on independence and risk. Workflow validates declared assignments and completion. The CLI needs no separate paid model calls.
- The lead owns the v1 checkpoint. Retrying a stage starts a fresh set of assignments. Events from trusted Codex project hooks are optional and separate from evidence. Associate events by session without reading transcripts.
- Use one read-only local HTTP server with fixed resources. Poll for updates, keep the last known state on failure, and support keyboard and mobile screens. No additional OpenCode or Orca client is required.
- To roll back, stop the server, disable project hooks, and retain .work. Existing tasks read as Auto. Keep raw checkpoints local.
