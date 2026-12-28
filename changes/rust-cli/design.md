# Native CLI design

[Proposal](proposal.md)

Use an isolated Cargo workspace under .agents/cli with a locked dependency graph. Share checkpoint v1, legacy acceptance and Git revision logic. Keep command parsing and rendering separate from state changes. Migrate reads and Graphify first, followed by workflow transitions and distribution. Preserve JavaScript imports for consumers.

Resolve the implementation before dispatch. Never retry a failed write through a second runtime. Validate before commit and preserve task locks, permissions and tree isolation. Under the lock check event IDs and digests against persisted history. Return Already recorded for a replay and reject conflicting events. Preserve recovery for interruption between roadmap and checkpoint renames.

Ship reviewed paths through the template manifest and distribution payload. Keep prior entrypoints available for rollback against the same data. Compare output, exit status and file effects on independent copies. Run native tests without Node, exercise invalid links, stale acceptance, competing writers, replay, Git revisions and the packed install, upgrade and uninstall paths. Measure package startup separately.
