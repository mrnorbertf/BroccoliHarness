# CLI and platform roadmap

## Current interface

Run these commands from the BroccoliHarness root. Success returns 0. Profile and write errors return a nonzero code and a message on stderr.

| Command | Result |
| --- | --- |
| `pnpm broccoli suggest "DESCRIPTION"` | Shows three reference sites for the first screen. Runs offline without writing files |
| `pnpm broccoli init SLUG [--brief TEXT] [--out DIR]` | Suggests sites from a brief. Downloads one guide after selection and prepares DESIGN.md. Interactive mode also offers manual selection. Use `--config FILE` in place of SLUG |
| `pnpm broccoli plan FILE` | Validates YAML and prints JSON without writing files. `modules` gives integration order and `implied` lists inferred dependencies |
| `pnpm broccoli create SLUG [--out DIR]` | Generates the base web profile with the standard infrastructure target. The output path defaults to SLUG relative to the current directory |
| `pnpm broccoli create --config FILE [--out DIR]` | Validates the profile, saves normalized YAML and generates the same starter slice with the configured name |
| `pnpm plan` inside a product | Recalculates the plan without changing sources, dependencies or data |

The parent of DIR must exist. The generator rejects every existing destination, including an empty directory. Choose a sibling directory for an independent history. For an existing product, [compare against a reference project](../.agents/skills/broccoli-adopt/SKILL.md). Renaming `product` after generation requires coordinated changes to the app and tests.

For a known reference, run `pnpm broccoli create garden --brief "Family task planner" --reference linear --out ../garden`. These flags also work with `create --config FILE`. Use a single line up to 500 characters. The profile records `guide: shadcn` and the reference domain. Conflicting sources stop the command. YAML fields alone cause no network requests.

Downloads use [known IDs](../scripts/design-suggestions.mjs) from shadcn.io only, with a 15-second timeout and 256 KiB limit. Redirects are forbidden. On failure, retry or provide a local file.

Use `--design-md FILE` with `init` or `create` to supply a nonempty local UTF-8 Markdown file with a `.md` extension. The generator rejects symlinks. Check for secrets before copying. The guide becomes `docs/design-reference.md`, linked from root `DESIGN.md`. The original path stays outside the YAML. Manual mode leaves the brief ready for completion.

## broccoli.yaml schema

See the [full profile example](../examples/reading-list.yaml). Unknown keys are rejected. Use unquoted booleans. Keep secrets, access credentials and addresses containing credentials out of this file.

| Field | Value |
| --- | --- |
| product | Required slug up to 63 characters. Start with a lowercase Latin letter and use lowercase letters, digits and single hyphens |
| platforms | If present, web must be true. desktop, ios and android target Tauri |
| design | Optional guide, logo, icons and landing, each one ID from the [catalog](design.md) or `own`. If present, sites is a nonempty list of domains without schemes, paths or query parameters. See the [example](../examples/design.yaml) |
| modules | Module flags from the [matrix](../.agents/modules.yaml). Omitted requirements are inferred. Explicit false blocks dependent features |
| ai | Set enabled=true for AI. Use flags from the ai group in the matrix. For Telegram and MCP use bots: [telegram], mcp.client and mcp.server. For agents, apply the [product agent standard](product-agents.md) |
| ai.inference and ai.compute | Inference defaults to remote and supports local or hybrid. Media compute defaults to local_first and supports local_only, adaptive, server_first and server_only. See the [consent policy](decisions.md) |
| infrastructure | deployment supports docker-compose. Target [profiles](operations.md) include minimal, standard (default), multi-product, growth and workers |
| harness | Keep `icm`, `architecture_tests` and `graphify` enabled. Graphify validates linked change documents locally. Additional source indexing requires separate qualification. Starter checks cover the OpenAPI snapshot, health response and workflow links. Add module import checks when extending the template |

Enabling rag adds content_ingestion and search, which require storage and jobs. If storage=false, the command fails with the dependency chain. Until shared libraries exist, the plan defines the scope and order of work.

Design selection leaves `ai.enabled` and app styles as they are and requires no provider registration. Allowed IDs live in [.agents/design.yaml](../.agents/design.yaml). Skipped categories get no provider. If you edit YAML after generation, update the brief manually.

## Optional developer tooling

The [agent workspace](monitor-workspace.md) extends the local task monitor with backlog dispatch, discussion and review. It has its own installation and lifecycle. A product can use the CLI and read-only monitor without enabling it. See the [acceptance rehearsal](monitor-workspace.md#acceptance-rehearsal) for coverage and limits.

## Next steps

Follow the [roadmap](../ROADMAP.md) for priority. First exercise incomplete implementation, stale evidence and missing dependencies in a generated project. Keep solo planning in Markdown and evaluate each optional coordination feature against the same tasks.

1. **Adopt the process.** Follow the [adoption checklist](audit.md) to compare a clean start and a resumed task on two revisions. Preserve existing worktree rules and code indexes. Record the cost and outcome of each trial.
2. **Run the first application path.** Test the [reading list pilot](architecture.md#first-application-pilot) with PostgreSQL, Rauthy, import, RAG, task creation and MCP. Capture access, search quality, retries, deletion, budget and recovery evidence.
3. **Extract shared libraries.** With a second consumer, establish package boundaries, versioning and a compatibility test for both. Then add `module add`, `agent create`, `bot create` and `mcp expose` with previews, migrations, access checks and rollback.
4. **Rehearse delivery.** Measure standard on a temporary Linux host and rehearse backup, restore and rollback before adding benchmark and deploy commands. Verify Tauri build, signing, IPC, offline behavior and the audio upload opt-out on a real device.
5. **Evaluate the harness.** Rerun synthetic tests on each change. Save live trials in two clients and any broader graph indexing qualification with SHA, permissions, telemetry and limitations. See the [process](harness.md).
