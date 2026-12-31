# Project extensions in BroccoliHarness 0.10.0

A product needs its own review steps and evidence without maintaining a fork of the runner. Put shared project decisions in Git under `.broccoli/`. Keep private defaults in the ignored `.broccoli.local/`. Keep the product application, runtime prompts and production skills in their existing locations.

## Ownership and data flow

| Owner | Files | Why |
| --- | --- | --- |
| Distribution | Installed entries in `.agents/managed.json`, including router, core roles under `.codex/`, version and this guide | Detect drift before replacing any file |
| Project | `.broccoli/`, change documents under `changes/`, root instructions, package scripts, dependencies, other docs and application | Preserve domain rules across updates |
| Developer | `.broccoli.local/config.yaml` | Limit dispatch costs locally |
| Runner | `.work/` | Keep checkpoints and task evidence separate from policy |

```mermaid
flowchart LR
  A[Core route] --> C[Validate and expand]
  B[Project extensions] --> C
  C --> D[Plan and select stages]
  D --> E[Checkpoint with workflow digest]
  E --> F[Stage card]
  F --> G[Worker result and evidence]
  G --> H{Accepted?}
  H -->|Next stage| F
  H -->|Block| I[Lead review]
  H -->|Implementation complete| J[Verification and delivery]
```

The planner selects a base route from the task. A variant with a nonempty scope list matches when all its scopes are present and its base matches. Multiple matches require an explicit choice. An explicit variant supplies its base and required scopes. The planner still applies risk, role and verification rules. The expanded route describes eligible steps. Inspect the actual task plan for selected work.

## Add a media review

From a product with dependencies installed, add `media` to the scopes in `.broccoli/config.yaml`. Preserve existing entries. Create the listed knowledge file with the project's invariant and evidence requirements.

```yaml
version: 1
scopes: [media]
knowledge: [knowledge/project.md]
# Optional product module profile, relative to .broccoli/
# profile: profile.yaml
```

Use the local CLI below or the product's `pnpm broccoli` or `npm run broccoli --` script where installed. From the distribution checkout use `pnpm broccoli add ... --project /path/to/product`. Create dependencies first.

```sh
node .agents/scripts/extension-cli.mjs add role editor
node .agents/scripts/extension-cli.mjs add stage mediareview --owner editor
node .agents/scripts/extension-cli.mjs add skill film-timeline --scope media --stages mediareview,implement
node .agents/scripts/extension-cli.mjs add workflow media-feature --scope media --extends feature --insert mediareview --after design
node .agents/scripts/extension-cli.mjs validate
node .agents/scripts/extension-cli.mjs inspect workflow media-feature
```

Edit the scaffolded files. Use lowercase letters for roles and stages. Use lowercase names starting with a letter for workflows, skills and scopes. Digits and hyphens are allowed there. Keep names distinct from built-ins. Skill names starting with `broccoli-` are reserved.

| Path under .broccoli | Contract |
| --- | --- |
| `roles/editor.toml` | Matching name, description, developer_instructions and read-only sandbox_mode. The card supplies the guide to the worker. |
| `stages/mediareview/CONTEXT.md` | Keep the generated owner link. Describe input artifacts, decision criteria, evidence and when to block. |
| `skills/film-timeline/SKILL.md` | YAML front matter with name, description, scopes and stages. Include the procedure in the body. The stage and at least one scope must match. |
| `knowledge/project.md` | Short durable rules. Cards reference configured files. Put specialist detail in skills to limit repeated reading. |
| `workflows/media-feature.yaml` | Extend one core route. Insert declared stages once, preserving milestone order and the verification boundary. |

```yaml
id: media-feature
extends: feature
scopes: [media]
stages:
  - insert: mediareview
    after: design
```

For example, require the editor to find the source revision in the design, identify the planned provenance test and report a blocker if either is missing. A read-only worker returns evidence to the lead. It cannot change the checkpoint. Each dispatch rebuilds the card from the goal, accepted inputs, stage contract, role and matching skills. The lead retains responsibility for transitions and independent verification.

Commit extensions before starting an isolated worktree. Previewing a plan does not call a model. Start the manual workflow from the initiating checkout.

```sh
node .agents/scripts/plan.mjs "Build a title" --scope media
node .agents/scripts/workflow.mjs start title adaptive "Build a title" --workflow media-feature
node .agents/scripts/workflow.mjs card title
```

Authorized stage execution also accepts `--workflow media-feature` on `workflow run`. A changed variant digest blocks continuation. Restore the accepted inputs or plan a fresh task. Keep unfinished trees intact.

## Costs and checks

In `.broccoli/strategies.yaml` replace individual weight rows. Auto chooses the highest eligible positive weight. Weights express preferences, not measured success rates. A variant and risk row precedes a base route and risk row, then the risk default. Double requires verification.

```yaml
version: 1
weights:
  media-feature.medium: { solo: 1, double: 2 }
```

For a local dispatch budget put `{version: 1, budget: 8}` in `.broccoli.local/config.yaml` and ignore that directory in Git. Allowed budgets are 1 through 64. Local settings cannot define roles or remove checks.

For standard pnpm projects, reference existing project scripts in `.broccoli/checks.json`, for example `{"check":["lint:media"],"ci":["test:media"]}`. These extend the standard checks. For an adopted npm project move the complete legacy `package.json` field `broccoliChecks` into that file as its top-level object and remove the old field in the same commit. Keep the referenced npm scripts. Duplicate sources fail validation. Review script changes as executable code. Full verification checks required evidence from the baseline and the candidate.

## Update an existing checkout

Use a trusted distribution checkout with its dependencies installed. Finish active checkpoints first. Keep a clean Git recovery point. From the **distribution** run the following against the product path.

```sh
pnpm broccoli upgrade /path/to/product --dry-run
pnpm broccoli upgrade /path/to/product
pnpm broccoli validate --project /path/to/product
pnpm broccoli upgrade /path/to/product --dry-run
```

The first upgrade from 0.6.0 compares installed bytes with the shipped baseline. Later upgrades use the installed manifest. A modified managed file or colliding new path stops the upgrade. Save the diff, port product rules to extensions and restore the original managed bytes before retrying. Never edit hashes to accept a conflict. Keep formatters from rewriting managed files. If interrupted, inspect the staging directory and compare against Git before restoring the affected files.

The updater leaves project configuration and package files alone. On upgrade to 0.8, follow the [artifact guide](artifacts.md) to add the `artifacts` and `artifacts:validate` scripts, install the pinned Graphify tool in development and CI, and migrate active decisions. Retain historical records. On a first adoption create the config and knowledge files above, ignore the private directory, point root instructions at project knowledge and optionally add the package script `"broccoli": "node .agents/scripts/extension-cli.mjs"`. Check dependency compatibility and maintain project documentation separately. Repeating the preview should report zero changes. Inspect the effective workflow, run product CI and commit the managed update and project migration together. To roll back a committed upgrade revert that commit as a unit.

### Profile transition in 0.8

The profile loader accepts a legacy `harness.openspec: true`, removes it in memory and leaves the original file untouched. Remove the obsolete field when updating your profile. If the same legacy profile disabled Graphify, that setting applied to optional source indexing. For a profile with only `graphify: false`, remove the flag or set it to `true` before validation. Graphify is required for linked change documents. The validator does not index the repository or install Git hooks.
