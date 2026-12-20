---
name: broccoli-release
description: Prepare a release or verify recovery using a runbook and immutable artifact.
---

# Release readiness

Require full CI for the release revision. Declare `--roles release` at start or append `--full` to workflow verify. Read the [operations profile](../../../docs/operations.md). Identify environment, owner, verified SHA, candidate digest, and previous digest. Collect check links, schema version, backup availability, and clean-environment restore results.

Check migration order against previous-version compatibility. Record a user-path smoke test, stop criteria, app rollback order, and separate data recovery actions. For self-hosting, include target profile measurements and external monitoring status.

Return the release record, readiness decision, and blockers. Deployment, production changes, and external messages require separate authorization.
