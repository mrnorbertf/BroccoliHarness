# Skills catalog

The catalog is shared across projects. The route and stage select relevant skills, and project profiles add domain context. Invoke available platform skills by ID. Qualify external candidates on a real project case before pinning them.

## UI stage methods

- [frontend-design](https://github.com/anthropics/skills/blob/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/frontend-design/SKILL.md) → `broccoli-frontend-design` · Create a distinctive visual hierarchy grounded in the brief.
- [web-design-guidelines](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/web-design-guidelines/SKILL.md) → `broccoli-web-design-guidelines` · Audit web UI states, navigation, input and rendering.
- [ui-ux-pro-max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/blob/c0bde09e2d215e6572682ee278f78f8676465a54/.claude/skills/ui-ux-pro-max/SKILL.md) → `broccoli-ui-ux-pro-max` · Select a design system for a product, task and platform.
- [bencium-innovative-ux-designer](https://github.com/bencium/bencium-marketplace/blob/00261c116a1daa02c7ade19d9ad2a6820a75913a/bencium-innovative-ux-designer/skills/bencium-innovative-ux-designer/SKILL.md) → `broccoli-bencium-ux-designer` · Design a responsive user journey with clear feedback and recovery.
- [accessibility-inspect](https://github.com/AccessLint/skills/blob/d21ef5851de3a36f537aafc0582cdd2092a341a0/plugins/accesslint/skills/accessibility-inspect/SKILL.md) → `broccoli-accesslint` · Inspect accessibility in the running interface and report evidence limits.
- [vercel-react-native-skills](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-native-skills/SKILL.md) → `broccoli-react-native-skills` · Design and inspect React Native and Expo interaction on a device.

See [UI review](ui-review.md) for per-surface evidence and limits.

## Built-in skills

| Skill | Example request |
| --- | --- |
| [broccoli-create](../.agents/skills/broccoli-create/SKILL.md) | Create a project in a sibling directory from my profile and verify it starts |
| [broccoli-adopt](../.agents/skills/broccoli-adopt/SKILL.md) | Compare the local harness with a reference and bring over only the routes |
| [broccoli-roadmap](../.agents/skills/broccoli-roadmap/SKILL.md) | Show completed goals and what is available next |
| [broccoli-change](../.agents/skills/broccoli-change/SKILL.md) | Fix duplicate task creation after a connection loss |
| [broccoli-module](../.agents/skills/broccoli-module/SKILL.md) | Scaffold a task module with one operation and an API test |
| [broccoli-ai](../.agents/skills/broccoli-ai/SKILL.md) | Apply the [product agent standard](product-agents.md) to context, tool approval, recovery and evaluation. Select with `ai` or `mcp` |
| [broccoli-verify](../.agents/skills/broccoli-verify/SKILL.md) | Check acceptance, a different user's session and retries |
| [broccoli-handoff](../.agents/skills/broccoli-handoff/SKILL.md) | Resume a task after a failed verify |
| [broccoli-release](../.agents/skills/broccoli-release/SKILL.md) | Check release readiness evidence, migration and recovery |

The first two skills run in BroccoliHarness. The rest are copied into the product. These instructions version with the harness. Open SKILL.md directly if the client does not discover the skill.

## Stack adaptations

BroccoliHarness ships 23 external skill packages alongside nine first-party skills. Generated products and existing projects install the selected packages through the same release manifest. The [source registry](../.agents/skill-sources.yaml) records routing, the source repository and directory, commit and tree, the entry and package hashes, and the [license notices](../.agents/licenses/).

Each external `SKILL.md` matches the pinned upstream entry. Read the adjacent `BROCCOLI.md` for integration, project boundaries, evidence expectations and authorization. The package manifest lists the SHA-256 of each installed file. The harness archive retains [entry snapshots](../vendor/skills/) for source comparison. Installation, adoption and upgrades preserve original bytes and relative resource paths.

The stable `broccoli-bencium-ux-designer` ID now points to Innovative and its four reference files. [Controlled](https://github.com/bencium/bencium-marketplace/tree/00261c116a1daa02c7ade19d9ad2a6820a75913a/bencium-controlled-ux-designer) was the previous pin and remains separately available upstream. Apply Innovative only where the brief calls for open visual direction. Preserve established systems for ordinary UI changes.

| Broccoli skill | Parent | Stack-specific changes |
| --- | --- | --- |
| [broccoli-rust-patterns](../.agents/skills/broccoli-rust-patterns/SKILL.md) | [rust-patterns](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/rust-patterns/SKILL.md) | Domain types, one operation for HTTP and MCP, errors at the boundary |
| [broccoli-rust-async-patterns](../.agents/skills/broccoli-rust-async-patterns/SKILL.md) | [rust-async-patterns](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/plugins/systems-programming/skills/rust-async-patterns/SKILL.md) | Cancellation, bounded queues, idempotency and available Tokio features |
| [broccoli-axum-development](../.agents/skills/broccoli-axum-development/SKILL.md) | [axum-development](https://github.com/sickn33/agentic-awesome-skills/blob/72acc7330fc34dfbb871d0cce2c20f55ba12e00c/skills/axum-development/SKILL.md) | Axum 0.8, Tower, in-process tests and Utoipa snapshot |
| [broccoli-rust-testing](../.agents/skills/broccoli-rust-testing/SKILL.md) | [rust-testing](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/rust-testing/SKILL.md) | Real route, errors and schema check without a fixed coverage target |
| [broccoli-typescript-patterns](../.agents/skills/broccoli-typescript-patterns/SKILL.md) | [typescript-patterns](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/typescript-patterns/SKILL.md) | Validate unknown values and check that the response belongs to the product |
| [broccoli-vite-patterns](../.agents/skills/broccoli-vite-patterns/SKILL.md) | [vite-patterns](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/vite-patterns/SKILL.md) | 5173 → 3100 proxy, Vite and Tailwind build, shared workspace |
| [broccoli-vercel-react-best-practices](../.agents/skills/broccoli-vercel-react-best-practices/SKILL.md) | [vercel-react-best-practices](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-best-practices/SKILL.md) | React SPA practices and measurement-based comparisons |
| [broccoli-tailwind-design-system](../.agents/skills/broccoli-tailwind-design-system/SKILL.md) | [tailwind-design-system](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/plugins/frontend-mobile-development/skills/tailwind-design-system/SKILL.md) | Tailwind 4 theme tokens and Base UI states |
| [broccoli-vercel-composition-patterns](../.agents/skills/broccoli-vercel-composition-patterns/SKILL.md) | [vercel-composition-patterns](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/composition-patterns/SKILL.md) | Composition without nested buttons, ref and event contracts |
| [broccoli-better-accessibility](../.agents/skills/broccoli-better-accessibility/SKILL.md) | [better-accessibility](https://github.com/jakubkrehel/skills/blob/2c72762dbc0c87b787ee4ec3e8c9de2579e57c5a/skills/better-accessibility/SKILL.md) | Keyboard and announcement checks independent of adjacent UX skills |
| [broccoli-react-testing](../.agents/skills/broccoli-react-testing/SKILL.md) | [react-testing](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/react-testing/SKILL.md) | Vitest for pure logic and Playwright for DOM, with no Jest or MSW installation |
| [broccoli-playwright-expert](../.agents/skills/broccoli-playwright-expert/SKILL.md) | [playwright-expert](https://github.com/Jeffallan/claude-skills/blob/3ec73623cbee63121b9d5717ada358ca2d50889c/plugin/skills/playwright-expert/SKILL.md) | Two local servers, one network failure, keyboard retry |

### Documentation, landing pages and dashboards

The lead sets the scope at workflow start. For one-off work, call the local skill by name. The source plugins and dependencies require no installation.

| Scope and local skill | Example assignment | Parent |
| --- | --- | --- |
| `creative` · [broccoli-antialgorithm](../.agents/skills/broccoli-antialgorithm/SKILL.md) | Write a heading for a team investigating a delay. See if the same heading fits another product unchanged. | [antialgorithm](https://github.com/mankidev/antialgorithm/blob/c40b60225b07eae3b720c716f393820caae36bd6/SKILL.md) · [MIT](../.agents/licenses/mankidev.md) |
| `landing` · [broccoli-scrolltide](../.agents/skills/broccoli-scrolltide/SKILL.md) | Show how a task reaches a blocked stage. Check five scroll positions, the static result and keyboard access to the action. | [scrolltide-ai-studio](https://github.com/scrolltide/ai-studio-skill/blob/c8f31ea93ee21ffc1531f7acdcc9a76d9775f062/skills/scrolltide-ai-studio/SKILL.md) · [MIT for instructions](../.agents/licenses/scrolltide.md) |
| `visualize` · [broccoli-visualize](../.agents/skills/broccoli-visualize/SKILL.md) | Let a reader change a condition and step through the process. Compare the result with sources and the text explanation. | [visualize](https://github.com/Aaryan1524/Visualize/blob/b4811cfd3c1b7ebb3907979a22be6879c86052d2/SKILL.md) · [MIT](../.agents/licenses/Aaryan1524.md) |

```sh
pnpm workflow skills design creative
pnpm workflow skills design creative,landing
pnpm workflow skills verify visualize
```

For creative choices on a screen, add `ui` to `creative`. The `landing` and `visualize` scopes include `ui` automatically. Plain `ui` includes Visualize for explaining interactions. The creative skills apply at discovery, requirements, design, implement, verify, collect and compare.

Antialgorithm generators and Scrolltide patterns ship with their original relative paths. The [Scrolltide library license](https://github.com/scrolltide/ai-studio-skill/blob/c8f31ea93ee21ffc1531f7acdcc9a76d9775f062/LICENSE) reserves redistribution of library builds and their assets. Install those directly from the upstream package if the owner authorizes that use. To run the full Visualize Studio pipeline, use a separately installed checkout at the pinned commit. Its reference manuals and entry ship locally. Each package manifest identifies external capabilities. Broccoli does not invoke bundled scripts, install runtimes, use credentials or publish output during installation or routing.

**Task monitor pilot.** In a tutorial model, let a reader disconnect. While the monitor retains the last snapshot, the server blocks the example task. On reconnection, show the reason for the block. The live dashboard always displays the current task and connection state. [Monitor design guide](../.agents/dashboard/DESIGN.md)

Compare the diagram with short written instructions. Ask whether the data is current and what changes on reconnection. Measure time and mistakes. Keep the interactive version if it improves speed or accuracy while preserving accessibility. Check keyboard, focus and reduced motion at 390 and 1440 px. Use the [browser test](../.agents/cli/tests/browser/dashboard.rs) to confirm expected behavior.

### Verification

The three creative SKILL.md files and licenses were checked against pinned GitHub sources. In a disposable product, `--scope creative,landing,visualize` yielded three local skills and UI rules at design. [Tests](../.agents/cli/tests/project_contracts/routing.rs) cover independent scope selection, required `--ds`, deduplication and root source updates. Reader outcomes still need measurement.

On December 20, 2026, original files and resources in 12 upstream directories were checked against GitHub. The directories contained Markdown, JSON and YAML. Install and command examples were read as text. The local adaptations require no upstream scripts, hooks, agents, Next.js rules or test dependencies. Review external resources at the pinned links.

Eleven of the first 12 parents list MIT in their license or skill metadata. Vercel attribution and MIT text were retained from the two SKILL.md headers. The Axum adaptation retains attribution to ShianMike, its original link and adaptation notice, [LICENSE-CONTENT](https://github.com/sickn33/agentic-awesome-skills/blob/72acc7330fc34dfbb871d0cce2c20f55ba12e00c/LICENSE-CONTENT) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). That upstream's code has a separate MIT notice.

The pilot ran in a disposable product on macOS arm64 with Node 24.18.0, pnpm 11.25.0 and Rust 1.98.0. Baseline check:ci passed. A new Vitest test showed that a versionless response was accepted. The pilot made the Cargo version mandatory, updated the OpenAPI snapshot, validated the response and displayed the version. Checks covered the Router without a port, 404, an invalid type at 320 px, connection loss and keyboard retry. Two Cargo, two Vitest and two Playwright tests passed. The version change stayed in the pilot. The pilot measured compatibility. Skill-specific gains, live screen reader use and Tokio load remain open.

### Checking for updates

- `pnpm skills:check` validates offline routing, entry snapshots, the package inventory and every declared file digest. The packaged CLI runs the same check on installed projects without vendor snapshots. A missing reference, script or data file fails even if the installed entry still matches its original.
- `pnpm skills:updates` reads the public GitHub API. Add `--json` for a machine-readable report. A read-only GH_TOKEN can be supplied. Local files and task contents stay local.
- Exit code 0 means trees and root notices match, 2 means a changed directory, missing path or updated notice, and 1 means the check was incomplete. Changes outside watched paths need no action. For antialgorithm and Visualize, `.` means the repository root. Check `commit.tree.sha` and the presence of `SKILL.md`. Any tree change appears in the report, including examples.
- BroccoliHarness [GitHub Actions](../.github/workflows/skill-updates.yml) checks sources Mondays at 07:17 UTC and on manual runs once the workflow is published to the default branch. Review changes in the log. The job leaves updates uncommitted and ordinary PRs can continue when GitHub is unavailable.

### Upgrading

1. Open the report's compare link. Check the new SHA, location, full directory, licenses, dependencies, access and side effects. If a file is missing, investigate where it moved and verify its identity.
2. Retrieve the pinned directory into a temporary location. Compare the full entry, dependencies and licenses. Preserve original bytes in the package and record any restricted or separately installed dependencies. Put project-specific instructions in `BROCCOLI.md`. Refresh the resource hashes and template manifest together.
3. Replace the original snapshot byte-for-byte. Update commit, tree and SHA-256 using `shasum -a 256`, and update path, parent and notice if needed. Fix links in SKILL.md and this table. Keep the original audit as a historical snapshot.
4. Run `pnpm skills:check`, `pnpm skills:updates`, a task in the affected scope and `pnpm check:ci`. Record evidence and harness version. Use [broccoli-adopt](../.agents/skills/broccoli-adopt/SKILL.md) for existing products. Roll back registry, snapshots, notices and adaptation together.

## Product research

Use one or both scopes at discovery, collect and compare. Each skill also works when opened directly. The Broccoli adaptations work with public sources available in the current client. Optional external runtimes require separate installation and authorization. The release checks cover workflow routing and packaging with no external runtime required.

| Scope and local skill | Use | Parent |
| --- | --- | --- |
| `search` · [broccoli-agent-reach](../.agents/skills/broccoli-agent-reach/SKILL.md) | Find and read public sources, including project docs, posts, public comments, captions, transcripts and public listings. Use an authorized public connector to fill coverage gaps. | [agent-reach](https://github.com/Panniantong/Agent-Reach/blob/3bf3f00078d32d023b3ee150906e7cd006312e8a/agent_reach/skill/SKILL.md) · [MIT](../.agents/licenses/Panniantong.md) |
| `analogs` · [broccoli-rea](../.agents/skills/broccoli-rea/SKILL.md) | Compare products for a common user scenario. Combine public sources and observed behavior with optional read-only inspection of authorized local artifacts. | [reverse-engineer-anything](https://github.com/morluto/rea/blob/4f792580986929039cd2a0bb7ab11c8ef9a26849/.agents/skills/reverse-engineer-anything/SKILL.md) · [MIT](../.agents/licenses/morluto.md) |

```sh
pnpm workflow start compare-readers research "Compare how readers recover an interrupted import" --scope search,analogs
pnpm workflow skills collect search,analogs
```

Use the search results to identify candidates. For each candidate, document the scenario, observed outcome, version, source and any missing evidence. Keep shared reports free of credentials, private data and raw session captures.

## External skills and candidates

The [GitHub survey](skills-github.md) uses a threshold above 10,000 stars. It includes 23 repositories, links to pinned revisions and 12 Rust and React adaptation sources. The table below groups additional candidates by task.

| When | Use | Source |
| --- | --- | --- |
| Bootstrap or restructure a harness | ICM Architect for context and dependency maps and Walk Test | [RinDig/icm-architect](https://github.com/RinDig/icm-architect) |
| Material behavior change | Follow the local change skill. Draft scenarios in the proposal and link the technical and visual plans | [Artifact guide](artifacts.md) |
| Find source relationships | Graphify with allowed inputs from the project profile | [Graphify-Labs/graphify](https://github.com/Graphify-Labs/graphify) |
| Architecture decision | Compare module boundaries, data ownership, performance, reliability and delivery costs for the same scenario | [Architecture](architecture.md) · [Decisions](decisions.md) |
| Implementation, review and QA | Run project checks, request independent review for material risks and verify the rendered UI | [Verification](../.agents/skills/broccoli-verify/SKILL.md) · [Adoption checklist](audit.md) |
| Handoff and operations | Shared handoff, project release and restore runbooks, and evals for instruction changes | [Harness process](harness.md) · [Operations](operations.md) |

## Design and assets

| Goal | Candidate and conditions | Source |
| --- | --- | --- |
| New product UX and initial tokens | The bundled UI UX Pro Max search and data can be used locally when the owner authorizes the Python helper. Review against the user scenario and design system. Smoke test in Codex and test KMP and desktop recommendations before adoption | MIT, [v2.15.0](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/releases/tag/v2.15.0) · [Codex template](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/blob/a38d04c3d5c298c851dbe5e6ee1965ee3de42cb5/src/ui-ux-pro-max/templates/platforms/codex.json) |
| Web review and motion | Jakub Krehel `better-interface` for a deep review, with seven dependencies including `better-motion` and `better-accessibility`. Use the bundled Vercel Web Design Guidelines adaptation for a quick audit | MIT, [Jakub pin](https://github.com/jakubkrehel/skills/tree/0a657eaee0c43cbc6ec32ccb92abe9a946c972a6/skills) · [Vercel v1.1.0 pin](https://github.com/vercel-labs/agent-skills/blob/5a37a6329fbad3666c3207392a6a7c0110e92efb/skills/web-design-guidelines/SKILL.md) |
| Web components and rendered QA | `shadcn` with shadcn/ui. `frontend-testing-debugging` for rendered QA, interactions and viewport checks. Prefer project components and tokens | Codex skills. [shadcn docs](https://ui.shadcn.com/docs) · [Playwright](https://playwright.dev/docs/intro) |
| Raster illustrations | `imagegen` for bitmap output. Record usage terms and provenance. For books, follow editorial criteria, reference approval and release checks | Codex skill. [Image generation](https://platform.openai.com/docs/guides/image-generation) |
| Logo, favicon and app icon | Logo Design Skill on request. MIT covers tools and instructions. Third-party marks carry separate requirements. Check export and dependent steps before importing the skill without the reference library | [v1.4.5](https://github.com/kaankiziltug/logo-design-skill/releases/tag/v1.4.5) · [Trademark terms](https://github.com/kaankiziltug/logo-design-skill/blob/734090317a2155c5bf1ae8bd4cc85c6848a0128f/TRADEMARKS.md) |
| Posters and static graphics | Anthropic `canvas-design` for PNG or PDF. Review font terms. Figma can supply a finished design when the connector is available | Apache 2.0, [pinned canvas-design](https://github.com/anthropics/skills/tree/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/canvas-design) · [Figma MCP](https://developers.figma.com/docs/figma-mcp-server/) |

The selection considers project fit, dependencies, original sources, pinning and verification. [Top Agent Skills](https://top-agent-skills.com/top-skills-for-frontend-design) lists further candidates. Test the `ui-ux-pro-max` template in the target client. For the Vercel pilot, use the pinned rules snapshot. Anthropic's `brand-guidelines` describes the Anthropic identity.

**Design contract.** The proposal defines scenarios. The UX document describes visual states and interactions. The local design system defines tokens and components. A design link records the accepted version. For significant UI changes, check the main scenario, loading, empty and error states as applicable, key breakpoints, keyboard, focus, readability, reduced motion and a screen reader. For KMP, verify semantics on a target device or simulator. For media and brand assets, save the source, export variants, attribution, license and approved version. [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/) · [Compose accessibility](https://kotlinlang.org/docs/multiplatform/compose-accessibility.html)

## Provenance and updates

Before adding an external skill, record ID, upstream URL and commit, upstream and local paths, license including assets, activation, dependencies, patches, owner and smoke results. For platform skills, record provider, ID and version where available. Review scripts for network calls, installers, side effects, secrets and client compatibility. Pin external data and verify its integrity. Document updates and rollback. Review the upstream diff and rerun applicable checks on update.

For a first pilot, use available raster and rendered QA skills, one web review and UI UX Pro Max for a new design system. Add motion, logos and print graphics when the deliverable calls for them. Record the source, license and revision of each skill.
