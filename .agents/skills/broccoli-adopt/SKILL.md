---
name: broccoli-adopt
description: Adopt or upgrade BroccoliHarness in a repository with its own rules, stack, and change history.
---

# Adopt the harness

Map existing AGENTS, CLAUDE, .agents, .codex, worktrees, CI, specs, and handoffs. Use the [adoption checklist](../../../docs/audit.md) to compare workflows and verify the current SHA.

Complete the [Rust adoption assessment](../../../docs/audit.md#rust-adoption-assessment) before proposing changes to backend, CLI, tooling or quality gates. Preserve existing stacks and checks until the owner approves a migration.

Generate a temporary reference with the same CLI. Compare only the relevant instructions, routes, roles, and scripts. On upgrades, compare the old reference, local copy, and new reference. Keep owners, manual checks, and exceptions. Never overwrite a project directory with the template.

For application agents, compare the [standard](../../../docs/product-agents.md), [interaction guide](../../../docs/product-agent-experience.md), profile, broccoli-ai and scope selector together. Preserve existing grants and disabled features. Verify `pnpm workflow skills implement ai,mcp` prints broccoli-ai once. Older runners can use the local skill directly until upgraded.

Transfer each adapted skill with its [registry entry](../../skill-sources.yaml), license notice, and CLI support. Keep local changes separate from the parent version. Run `pnpm skills:check` and `pnpm workflow skills verify api,web`. See [upgrade steps](../../../docs/skills.md#upgrading).

Map local setup, check, check:ci, and artifacts:validate to working commands. Install the pinned Graphify tool for local and CI checks as described in the [artifact guide](../../../docs/artifacts.md). Preserve earlier requirements as history. Move current decisions into the matching proposal, design and applicable UX document. The full runner needs Node, pnpm, yaml, and smol-toml. For another stack, start with Markdown and document the differences. Exercise a bugfix through failure and recovery in a test directory. Record .agents/VERSION, deviations, evidence, and rollback.

When transferring [roles](../../../docs/harness.md#role-assignments), compare TOML, the [registry](../../role-sources.yaml), licenses, runner, validation scripts, dependencies, and lockfile. Run `pnpm roles:check` and `pnpm workflow roles verify api,web`. Preserve existing `--roles` assignments.

For 0.3.1, compare the YAML with [route stages](../../../docs/harness.md#routes). Transfer workflow modules including `.agents/scripts/roadmap.mjs`, the [roadmap skill](../broccoli-roadmap/SKILL.md), and the product's own ROADMAP.md. Preserve priorities. Run `pnpm roadmap check` and `pnpm workflow check`. If a linked task at deliver lacks roadmapDigest, run `pnpm workflow back ID verify "Workflow upgrade"` and gather fresh evidence. Run `pnpm artifacts:validate` after converting active work.

For 0.4.0, transfer the workflow runner together with `report.mjs`, `feedback.mjs` and `feedback-snapshot.mjs` from the generated reference. Merge the product feedback command, the Playwright evidence helper and the [monitor](../../../docs/harness.md#task-monitor) changes. Keep the local connection registry and the harness-only collection command in BroccoliHarness. Review the scoped `tar` override in `pnpm-workspace.yaml` with the matching lockfile. Check a frozen installation, `pnpm workflow report ID` for a synthetic task and `pnpm feedback report`. Preserve each project's private `.work/` directory.

For 0.4.1, compare the workflow scripts as a set. Include `execution.mjs`, `preflight.mjs`, `task-worktree.mjs` and `verify-candidate.mjs`, their callers, package scripts and the monitor. Review toolchain pins and local worktree ownership before adopting automatic isolation. Keep existing project checks and custom integration rules. Run preflight and rehearse an isolated task in a disposable checkout before switching. The optional agent workspace stays in BroccoliHarness.

For 0.4.2, compare `check-runner.mjs`, `verification-plan.mjs`, `verification.mjs`, the workflow scripts, monitor assets and package scripts against a new reference project. Preserve custom gates and keep full CI for integration and release. Rehearse a documentation edit and an explicit full check in an isolated checkout. Review [verification levels](../../../docs/harness.md#verification-levels) before enabling reuse.

For 0.4.2 to 0.5.0, compare both generated references with the product. Port the planner, [runtime and client bridge](../../../docs/adaptive-runtime.md), roles, stage guidance, task, scenario and verification modules together. Preserve the product package manager, custom checks, role ownership and approval boundaries. Finish or stop active attempts on the old runner and preserve their checkpoints and worktrees before switching. Install external skills and hooks only with explicit approval.

In a disposable checkout, rehearse an existing route, adaptive replan, duplicate client events, and [QA recovery with fresh independent review](../../../docs/adaptive-runtime.md#qa-evidence-and-targeted-recovery). Record the installed version and rollback point, then require full product CI before integration. To roll back, pause dispatch and stop workers. Preserve task edits and checkpoint history, restore the previous runner and matching checkpoint state, and reverify pending candidates.

## Project extensions

Keep product guidance, workflows, skills and checks in `.broccoli/`. Read the knowledge files listed in `.broccoli/config.yaml` when present. Follow the [extension guide](../../../docs/extension-layer.md) to validate changes and preview upgrades. Preserve managed files during adoption.
