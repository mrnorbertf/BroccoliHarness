# Broccoli architecture decisions

These decisions establish defaults for new projects. A product's code and checks confirm which integrations are active.

## ADR 001. Separate lifecycles

**Accepted.** BroccoliHarness owns the development process, starter template and checks. Broccoli Platform will ship versioned libraries. Each product keeps its profile, domain modules, lockfiles and adopted harness version.

Copy only starter code and a readable local copy of the process. Copying libraries into each product creates divergent implementations. Compare versions and local differences when upgrading. Rollback restores the previous instructions, packages and lockfiles. Extract a shared package after confirming a second consumer.

## ADR 002. One owner per operation

**Accepted.** HTTP, IPC, the bot and MCP pass a verified identity and input to one application operation. It checks permissions, limits and the idempotency key before writing, then stores the result and audit record. The same key and input return the stored result. The same key with different input is rejected. Tests compare effects across two channels and verify denial for another user.

Start with a modular monolith. Use PostgreSQL for state, FTS and optional pgvector for search, and Apalis for the queue. Extract a process when measurements or isolation and availability requirements justify it.

## ADR 003. Shared client

**Accepted.** React and TypeScript share the UI, tokens and typed contract. Tauri 2 is the default desktop and mobile container. Verify permissions, IPC, signing, offline behavior and updates on the target device. If a required integration is unavailable, record the prototype result and evaluate Capacitor as the mobile container. Existing projects keep their stack pending a separate decision.

## ADR 004. Local media processing

**Accepted.** Voice defaults to `local_first`. Recording, VAD, cleanup and recognition run on device. The client syncs authorized results with source ID, model version, timestamps, language and status. Sending raw data requires separate consent. Consent to transmit call audio covers the call itself. Server transcription requires its own consent.

Compute Router filters out options prohibited by policy, then considers RAM, acceleration, available models, battery, temperature, recording size, cost and deadline. `local_only` excludes server execution. `local_first` defers the job or uses an authorized fallback on constrained devices. `server_first` and `server_only` require permission and stop if server access is forbidden and the local path is unavailable. `adaptive` selects from authorized options. LLM inference selection is independent of media permissions.

The TranscriptionProvider contract supports whisper.cpp locally, faster-whisper on a measured server profile and an external adapter. Load models on demand and unload them after inactivity. Compare quality, time, peak memory and battery on one corpus. Verify that uploads require consent and offline retries produce no duplicates.

## ADR 005. Rust-first projects

Use Rust for new backends, CLI programs, internal tools and quality gates. A common toolchain lets teams reuse compiled code and test logic in process. Measure build and execution costs before claiming a speedup. Retain client and browser tooling where it exercises the actual runtime.

Full starters check known source paths in the existing Cargo test suite. File-specific reasons make deviations reviewable. Owners review the rationale and scripts outside the scanner's scope. Revisit the policy when a required SDK lacks Rust support, a project changes layout or measured costs outweigh the benefit. Existing projects adopt it through an explicit assessment and an approved migration plan.
