## Context

The lead manages one task. The local checkpoint references the Git revision and does not follow a clean clone. The project owner controls goal order.

## Goals / Non-Goals

Keep the plan in Git and update observable outcomes without duplicating tasks.md. Automatic task launches, external packages, and upgrades of existing repositories are outside scope.

## Decisions

- Version 1 uses Markdown with Now, Next, Later, Ideas, and Done. A row such as “- `slug` (after a, b) Expected outcome” defines one independently testable step. Dependencies are optional. Next order sets priority. The ID matches the workflow and OpenSpec when applicable. Split larger goals across rows.
- The lead links the request before starting or during discovery. Small unlinked tasks stay local, and research produces proposals. History does not set new priorities.
- Workflow validates the roadmap and moves linked rows at start, successful handoff, and reopening. Check the full revision before changing history, including ROADMAP.md. Record workflow facts without tool output. Keep acceptance evidence in the roadmap so it can be read without .work.
- The generator uses the profile and available brief. Copy the local skill and CLI through the existing mechanism. External skills remain uninstalled.

## Risks / Trade-offs

One lead writes the working roadmap. Check the original contents before replacing them. After an interruption, compare the roadmap and checkpoint, retry the transition, or return to verify. With an older version, keep the Markdown and remove automated transitions and commands. Leave existing products untouched.
