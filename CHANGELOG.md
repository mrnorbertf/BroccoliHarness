# Changelog

## 0.4.0 - 2026-12-20

BroccoliHarness 0.4.0 brings research, visual verification and workflow feedback to the harness and newly generated projects.

### What changed

- **Task monitor.** Follow current assignments in Workflow, inspect history in Activity and press `/` to find a task. The read-only monitor supports light and dark themes and keyboard navigation.
- **Product research.** Use `--scope search,analogs` to select the Agent Reach and REA skills together. The upstream tools are optional and require separate installation.
- **Verification reports.** Verification attempts and completed workflows write local Markdown reports with agent outcomes. The starter records keyboard focus, a pending request, a simulated outage and recovery at 390 and 1440 pixels.
- **Feedback.** Review recurring problems locally with `pnpm feedback review`. Connect selected projects with `pnpm feedback connect PATH` and refresh aggregate counts with `pnpm feedback collect`. Manual export and import are available across machines.
- **Development dependencies.** The harness and starter pin `tar` 8.1.10 for the `skills` dependency of OpenSpec 2.4.1.

### Upgrading

New projects receive the updated workflow and monitor automatically. Existing projects keep their files. Use the [adoption guide](.agents/skills/broccoli-adopt/SKILL.md) to review and apply updates selectively. Keep the local `.work/` folder private and review reports before sharing.

The optional workspace for dispatching tasks and messaging agents is documented in the [architecture proposal](docs/monitor-workspace.md). The shipped monitor remains read-only.
