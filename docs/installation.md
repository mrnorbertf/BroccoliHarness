# Broccoli CLI

Use Node.js 24.18 or newer, npm with npx, and Git on macOS or Linux. Work from a trusted project root. The executable and parsers ship in a single npm archive. No global npm install or development checkout is required on the receiving machine.

## Guided installation

```sh
npx --yes https://github.com/mrnorbertf/BroccoliHarness/releases/download/v0.10.0/broccoli-harness-0.10.0.tgz
```

In a terminal the bare command opens the wizard. Choose the current project or create a new directory. Move with the arrow keys, toggle components with Space and advance with Enter. Select the recommended bundle or search individual skills. Check the destination and selected components before installing. Escape or Ctrl+C cancels before confirmation. The npx flag accepts the package download only. Without a terminal, the bare command prints help.

Run the same command again in an installed project to change components. The wizard preselects your current settings. A generated application keeps its starter and engine because its package scripts depend on them. You can switch the skill set without altering its app code. For an adopted project, turn off the engine to retain only skills.

## Start with an existing project

From the project root, define this helper for the current shell. The examples below use it to run the same release as the wizard.

```sh
broccoli() { npx --yes https://github.com/mrnorbertf/BroccoliHarness/releases/download/v0.10.0/broccoli-harness-0.10.0.tgz "$@"; }
broccoli init --dry-run
```

Review the proposed files and detected checks. If no checks were detected, configure `.broccoli/adoption.json` after installation. For an npm project, see [check configuration](npm-adoption.md).

Run `broccoli init` for interactive selection or `broccoli init --yes` to accept defaults. To use an archive you already downloaded, run `npx --yes "file:$HOME/Downloads/broccoli-harness-0.10.0.tgz" init --dry-run` and remove `--dry-run` when ready.

To select specific agent integrations, install and inspect them with these commands.

```sh
broccoli init --agents codex,claude,cursor --profile recommended
broccoli doctor
broccoli dashboard
```

## Choose components

The CLI ships one archive. The flags control which files enter your project. Existing projects never receive the sample app from `init`. With no flags, `init` includes the engine and recommended skills, and `create` also includes the React and Rust starter.

| What you want | Command |
| --- | --- |
| Engine in your project, no bundled skills | `broccoli init --skills none --yes` |
| Engine and two selected skills | `broccoli init --skills visualize,better-accessibility --yes` |
| Skills only, no workflow or agent settings | `broccoli init --no-engine --skills visualize` |
| New directory for another stack | `broccoli create garden --template none --skills none` |
| Reference app alone | `broccoli create garden --no-engine --skills none` |
| Reference app with skills only | `broccoli create garden --no-engine --skills recommended` |
| Reference app and engine with your own skills | `broccoli create garden --skills none` |

Run `broccoli skills` for the shipped IDs. The `broccoli-` prefix is optional. Profiles control docs and check discovery separately. Skills-only installs include attribution files and an ownership inventory. They do not run the workflow. To remove the last component use `broccoli uninstall --yes`.

For your own routing, add `.broccoli/skills/project-review/SKILL.md` with this content and run `node .agents/scripts/workflow.mjs skills verify ui`.

```md
---
name: project-review
description: Review project controls against our design system.
scopes: [ui]
stages: [design, implement, verify]
---

Check keyboard focus and recovery against the project components.
```

The engine still requires visual review and functional evidence for UI work. A new directory without a stack has no native checks initially. Configure `.broccoli/adoption.json` before verification.

Use `broccoli update --skills none --dry-run` to preview removal, then omit `--dry-run` to apply it. Restore the bundle with `broccoli update --skills recommended`. Plain updates retain the selection. A local edit to an owned file blocks removal. In adopted projects use `broccoli update --no-engine` to keep only skills and `broccoli update --engine` to restore the workflow. Generated apps that depend on the workflow in package scripts and CI support skill changes only. Choose the starter at creation time. Updating never replaces application code.

## Agent integrations

Choose integrations on the first install. Codex and Other use AGENTS.md. Claude uses CLAUDE.md. Cursor uses a project rule. Existing guidance is retained around a managed block. The default follows existing agent files and falls back to Codex. Recommended includes local reference docs. Minimal keeps the workflow, roles, parser runtime, skills and notices but omits the reference library. Custom also lets you select existing package scripts, for example `broccoli init --profile custom --agents claude --checks typecheck,test`. Existing agent clients may need a fresh session to see project instructions.

Review the installation diff and commit it before starting a task in a separate Git worktree. Broccoli does not commit for you. For a first local task before the installation commit, use `--worktree off` on start with an existing Git commit. Ask your agent to use the Broccoli workflow or run:

```sh
node .agents/scripts/workflow.mjs check
node .agents/scripts/roadmap.mjs next
node .agents/scripts/plan.mjs "Improve the task editor"
```

The local scripts do not require the CLI package after installation. If ROADMAP.md already exists, Broccoli uses .broccoli/ROADMAP.md. It keeps the project's package files, application code, CI, OpenSpec history and local agent preferences. No hooks are enabled by adoption.

## How checks run

Inspect .broccoli/adoption.json before starting. Only run checks in trusted projects. Installation does not run app scripts. Verification uses an isolated Git candidate, the project's lockfile when supported, and native check commands. The active task and committed baseline protect the configured commands from removal. Validate scripts and coverage separately. A green exit from a custom command alone cannot prove a named scenario.

- npm, pnpm, Yarn or Bun use the existing check:ci script when present, otherwise detected lint, typecheck, test and build scripts. Use actual Node test titles like `[save] Save item` for named scenarios with node --test.
- Python uses python3 with pytest or unittest discovery. Activate the intended environment with its test dependencies first. For pytest, mark a named scenario with `@pytest.mark.broccoli("save", "Save item")`. Plain unittest provides a suite result only.
- Cargo projects use cargo test. In a mixed repository the detected root manager chooses one adapter. Review coverage and use a project check script for other stacks. If no checks were found, configure a supported manager and command arrays before verification. Empty check lists block acceptance.
- For material changes, install the pinned Graphify tool with `uv tool install graphifyy==0.8.25` and put it on PATH. `doctor --fix` can install a missing Graphify through uv. Browser capture needs Playwright and its Chromium binary in the project. Runnable applications must provide [application evidence](application-proof.md). Review the [UI contract](ui-review.md) for visual and functional checks.

## New applications

Run `broccoli create garden` in the parent directory. This generates a React and Rust app and runs pnpm run setup. Follow [starter prerequisites](../README.md#run-the-starter) for pnpm and Rust. Use `--no-install` to generate offline. If setup fails, the new directory stays intact. Fix the prerequisite and run `pnpm run setup` inside it. Existing directories are refused. The source repository's `pnpm broccoli init NAME` remains the interactive design wizard for a new starter.

## Maintenance

Run `broccoli update --dry-run` using the new archive, then `broccoli update`. Unmodified managed files follow the package version. Edited managed files block the transaction. Reconcile them manually. Keep user rules outside the managed markers. Doctor checks installed hashes and workflow structure. `doctor --fix` applies a safe update and restores missing managed files when the package still has the recorded bytes. It does not overwrite conflicting edits.

Use `broccoli uninstall --dry-run` and `broccoli uninstall --yes` to remove managed files. Finish active tasks first. History and edited roadmap and check settings survive removal. In generated projects this removes the managed workflow core. Review remaining application scripts, instructions and CI references before running them again. Empty parent directories may remain. If interrupted, preserve .broccoli-upgrade and use paths.json and the numbered backups to recover before retrying.

## Build the archive

In BroccoliHarness, run `pnpm install --frozen-lockfile` and `pnpm pack:cli`. The output under dist includes the reviewed template, built monitor and parser notices. The development package stays private. Verify the archive from outside the repository with an empty npm cache before releasing. Publishing requires a separate registry and license decision.


## Upgrade with unfinished tasks

For a managed upgrade from 0.9.0 to 0.10.0, pause workflow commands and background workers. Preview from the project directory with `broccoli update --resume-workflows --dry-run` and apply with `broccoli update --resume-workflows`. Active writers and managed-file conflicts stop the update. The installer preserves the checkpoints and records pre-upgrade acceptance gaps in the monitor.

### Continue after migration

Use the initiating checkout. Run `node .agents/scripts/workflow.mjs debt` or choose Acceptance debt in the monitor. The local snapshot pins checkpoint contents and roadmap rows. It does not supply a passing result. Unrelated work may start. Dependencies still require verified delivery. Keep the snapshot and original checkpoints together when restoring backups.

- For unfinished work run `node .agents/scripts/workflow.mjs resume ID "Reason"` after resolving the blocker and closing outstanding assignments.
- For a historical delivery run `node .agents/scripts/workflow.mjs reverify ID "Reason"`. UI work returns to design for current evidence. Research findings cannot certify implementation.
- For a new task use `node .agents/scripts/workflow.mjs start ID adaptive "Goal"`.

An existing task tree retains local files. Integrate the upgraded engine into that branch before verification. Resolve any conflicts with its owner. A missing tree can be replaced from the current committed base. An uncommitted installation will not propagate into new trees. Run `node .agents/scripts/workflow.mjs migrate` only for a manual installation without a previous snapshot. The managed installer already performs this step.
