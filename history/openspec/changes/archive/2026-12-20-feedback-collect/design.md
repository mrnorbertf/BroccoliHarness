## Decisions

Route the harness package command through a local entry point. Keep the generator's shared feedback CLI independent of the registry. Resolve project paths once and store them only in .work/feedback-projects.json. Assign the first unused slot unless explicitly binding a previous manual slot. Serialize registry changes and collection with a private lock. Disconnect clears the managed snapshot and frees its slot.

Reuse the journal reader in strict mode for collection and the same snapshot builder and atomic writer as manual transfer. Do not run any command in the source. Only the explicit list command shows paths. Missing, unreadable and corrupt inputs preserve previous counts. A new checkout with no journal yet can wait for its first event.

## Risks and rollback

Local paths are private and must stay in ignored storage. Refuse linked journals, redirected roots and self-connections. A stopped collector might leave a lock. Confirm no process is writing before removing a stale lock. Manual export and import remain available for disconnected projects.
