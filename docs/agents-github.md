# Broccoli agent roles from GitHub

Snapshot from December 20, 2026 UTC. BroccoliHarness 0.3.0 updated seven role guides and added explorer and contract. [Role assignments](harness.md#role-assignments) · [Source registry](../.agents/role-sources.yaml) · [Original files](../vendor/roles/)

Nine roles have 27 links to 23 files from eight MIT repositories. When `api-reviewer` changes, for example, review [reviewer](../.codex/agents/reviewer.toml) and [contract](../.codex/agents/contract.toml). Agent TOML files link to pinned sources in comments outside the model's working instructions.

## Sources

| Repository | Stars | License and revision | Contribution |
| --- | ---: | --- | --- |
| [obra/superpowers](https://github.com/obra/superpowers) | 341 136 | [MIT · 522986da](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/LICENSE) | Before-and-after implementer checks and two distinct reviewer conclusions |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | 325 484 | [MIT · 555c4411](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/LICENSE) | Find operation owners and review Rust, TypeScript and React |
| [msitarzewski/agency-agents](https://github.com/msitarzewski/agency-agents) | 177 004 | [MIT · dca2ec4d](https://github.com/msitarzewski/agency-agents/blob/dca2ec4dfad654e7e0b355786aa79566ecdeb7d1/LICENSE) | Match UI evidence to specific claims. Project tooling handles screenshots |
| [wshobson/agents](https://github.com/wshobson/agents) | 43 973 | [MIT · ec7a90c0](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/LICENSE) | Tokio, Axum and Tower assignments. React guidance for the project's Vite and Base UI stack |
| [github/awesome-copilot](https://github.com/github/awesome-copilot) | 42 285 | [MIT · ccf3a00b](https://github.com/github/awesome-copilot/blob/ccf3a00b8ff9e1f885aa0b6d6599d04ec11d226b/LICENSE) | Accessibility in a running app and Playwright scenarios independent of VS Code or Playwright MCP |
| [Yeachan-Heo/oh-my-codex](https://github.com/Yeachan-Heo/oh-my-codex) | 33 969 | [MIT · 384ce653](https://github.com/Yeachan-Heo/oh-my-codex/blob/384ce6532caa790330d2086c76759f0c5aec297b/LICENSE) | API compatibility, measurable criteria and delegation decisions. Broccoli runs its own CLI |
| [VoltAgent/awesome-claude-code-subagents](https://github.com/VoltAgent/awesome-claude-code-subagents) | 27 427 | [MIT · d58092ec](https://github.com/VoltAgent/awesome-claude-code-subagents/blob/d58092ecba03def44ffe690bd7deeecef6f01a07/LICENSE) | HTTP contracts and transition gates. Broccoli sets context management and model choices |
| [EveryInc/compound-engineering-plugin](https://github.com/EveryInc/compound-engineering-plugin) | 26 526 | [MIT · 2797c4f3](https://github.com/EveryInc/compound-engineering-plugin/blob/2797c4f322fdd0a11a7f3b1087599fa84442f084/LICENSE) | Missed scenarios, UI and MCP consistency, and rollback readiness |

The comparison included [openai/codex](https://github.com/openai/codex) with 139,299 stars, [Apache-2.0](https://github.com/openai/codex/blob/ad29dc197acc3e38c27f01969b6826214825e188/LICENSE) and a [NOTICE](https://github.com/openai/codex/blob/ad29dc197acc3e38c27f01969b6826214825e188/NOTICE). At this revision [explorer.toml](https://github.com/openai/codex/blob/ad29dc197acc3e38c27f01969b6826214825e188/codex-rs/core/assets/agent/builtins/explorer.toml) is empty and the [orchestrator guide](https://github.com/openai/codex/blob/ad29dc197acc3e38c27f01969b6826214825e188/codex-rs/core/templates/agents/orchestrator.md#L37-L42) favors active parallel work. The [ECC explorer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/.codex/agents/explorer.toml) is a narrower role example. [Broccoli](../AGENTS.md) defines Solo, Auto and Team.

The strict threshold above 10,000 stars applies to the repository containing the file. [VoltAgent/awesome-codex-subagents](https://github.com/VoltAgent/awesome-codex-subagents) fell below it with 6,682 stars. Its Claude Code counterpart has a separate count. Evaluate role outcomes independently of popularity.

## Changes to seven existing roles

The [routes](../.agents/workflows/) have 11 stages with five owners. Reviewer and release join when risk warrants it. The [role selector](../.agents/scripts/tasks.mjs) reads the first TOML link in the stage contract. Additional assignments preserve the owner. [Skill selection](skills.md) follows scope and stage.

This table records design provenance. The registry contains the complete active list and each parent's contribution. Links point to reviewed revisions. Some sources are instructions for individual calls within a skill. Broccoli imports adapted text and notices and defines models and permissions locally.

| # | Role and timing | Parent instructions | Assignment and acceptable result |
| ---: | --- | --- | --- |
| 1 | [lead](../.codex/agents/lead.toml) · discovery | [team-orchestrator](https://github.com/Yeachan-Heo/oh-my-codex/blob/384ce6532caa790330d2086c76759f0c5aec297b/prompts/team-orchestrator.md) | Before parallel work, name independent tasks, shared contract owner, file boundaries and integration check. Serialize edits to a shared write location |
| 2 | [analyst](../.codex/agents/analyst.toml) · collect or requirements preparation | [code-explorer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/agents/code-explorer.md#L23-L38) | Trace a React action through Axum to the write. Return files, symbols, existing checks and gaps, including pieces that are still missing |
| 3 | [analyst](../.codex/agents/analyst.toml) · requirements | [spec-flow-analyzer](https://github.com/EveryInc/compound-engineering-plugin/blob/2797c4f322fdd0a11a7f3b1087599fa84442f084/skills/ce-plan/references/agents/spec-flow-analyzer.md#L15-L40) · [analyst](https://github.com/Yeachan-Heo/oh-my-codex/blob/384ce6532caa790330d2086c76759f0c5aec297b/prompts/analyst.md#L10-L16) | Distinguish cancellation, failure before send and unknown outcome after write. Give each gap a WHEN/THEN, severity and acceptable assumption. Read-only analyst returns text and lead saves the accepted proposal |
| 4 | [architect](../.codex/agents/architect.toml) · design | [api-designer](https://github.com/VoltAgent/awesome-claude-code-subagents/blob/d58092ecba03def44ffe690bd7deeecef6f01a07/categories/01-core-development/api-designer.md#L11-L35) · [workflow-orchestrator](https://github.com/VoltAgent/awesome-claude-code-subagents/blob/d58092ecba03def44ffe690bd7deeecef6f01a07/categories/09-meta-orchestration/workflow-orchestrator.md#L24-L39) | Agree on states, retry, concurrent requests, key lifetime and content conflicts. Name the Utoipa schema owner, old-client behavior and rollback |
| 5 | [implementer](../.codex/agents/implementer.toml) · implement | [implementer-prompt](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/skills/subagent-driven-development/implementer-prompt.md#L119-L155) · [rust-pro](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/plugins/systems-programming/agents/rust-pro.md#L37-L46) | Return status, blockers or missing context, changed files and focused test results before and after. Cover Axum Router, OpenAPI snapshot and TS client in one scenario using project commands |
| 6 | [reviewer](../.codex/agents/reviewer.toml) · change review | [task-reviewer-prompt](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/skills/subagent-driven-development/task-reviewer-prompt.md#L94-L137) | Assess criteria and implementation separately. Give location, reproduction and check for each finding. Mark unconfirmed risks |
| 7 | [reviewer](../.codex/agents/reviewer.toml) · public API change | [api-reviewer](https://github.com/Yeachan-Heo/oh-my-codex/blob/384ce6532caa790330d2086c76759f0c5aec297b/prompts/api-reviewer.md#L10-L24) | Compare schemas, actual HTTP response and all consumers. Show broken calls, transition and migration for incompatibility. Check errors, null and missing fields |
| 8 | [reviewer](../.codex/agents/reviewer.toml) · selected by diff | [rust-reviewer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/agents/rust-reviewer.md#L40-L61) · [typescript-reviewer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/agents/typescript-reviewer.md#L45-L59) · [react-reviewer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/agents/react-reviewer.md#L19-L36) | Check Rust errors, blocking async work and queues, TS boundary data and Promise rejections, and React stale responses, focus and retries. Merge duplicate findings |
| 9 | [reviewer](../.codex/agents/reviewer.toml) · agent tools enabled | [agent-native-reviewer](https://github.com/EveryInc/compound-engineering-plugin/blob/2797c4f322fdd0a11a7f3b1087599fa84442f084/skills/ce-code-review/references/personas/agent-native-reviewer.md#L1-L15) | Compare result, data owner, errors and confirmation for existing authorized MCP operations with HTTP and UI. Record intentional differences and preserve permissions |
| 10 | [qa](../.codex/agents/qa.toml) · UI and E2E | [accessibility-runtime-tester](https://github.com/github/awesome-copilot/blob/ccf3a00b8ff9e1f885aa0b6d6599d04ec11d226b/agents/accessibility-runtime-tester.agent.md#L10-L29) · [testing-evidence-collector](https://github.com/msitarzewski/agency-agents/blob/dca2ec4dfad654e7e0b355786aa79566ecdeb7d1/testing/testing-evidence-collector.md#L21-L34) · [playwright-tester](https://github.com/github/awesome-copilot/blob/ccf3a00b8ff9e1f885aa0b6d6599d04ec11d226b/agents/playwright-tester.agent.md#L8-L14) | Check keyboard, focus after error and recovery. Capture visible state and confirm writes by reading server state. Name tested devices and assistive technology |
| 11 | [qa](../.codex/agents/qa.toml) · verify | [verifier](https://github.com/Yeachan-Heo/oh-my-codex/blob/384ce6532caa790330d2086c76759f0c5aec297b/prompts/verifier.md#L9-L30) · [pr-test-analyzer](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/agents/pr-test-analyzer.md#L17-L39) | For each criterion, distinguish success, reproduced defect and missing evidence. Record command, revision, expected and actual outcome. Missing mandatory evidence blocks delivery |
| 12 | [release](../.codex/agents/release.toml) · release preparation | [deployment-verification-agent](https://github.com/EveryInc/compound-engineering-plugin/blob/2797c4f322fdd0a11a7f3b1087599fa84442f084/skills/ce-code-review/references/personas/deployment-verification-agent.md#L1-L16) · [data-migration-reviewer](https://github.com/EveryInc/compound-engineering-plugin/blob/2797c4f322fdd0a11a7f3b1087599fa84442f084/skills/ce-code-review/references/personas/data-migration-reviewer.md) | For data changes, name the invariant, value before release, post-release check, stop signal and rollback check. The role is read-only. The operator authorizes external actions |

## Generated product pilot

The `role-pilot` research route used `--scope api,web --roles explorer,contract`. Both subagents used generated TOML. Explorer traced `Button → fetch → Vite proxy → Axum health → isReady`, found the schema owner and confirmed read-only behavior. Contract checked two proposed HTTP 200 responses against the template client.

| Service response | Prediction for current client | isReady Vitest result |
| --- | --- | --- |
| Original product and ok=true | Accepted | Accepted |
| Added version and retained existing fields | Accepted | Accepted |
| Replaced ok with ready=true | Rejected | Rejected |

The pilot checked route startup, reports and compatibility predictions on test data. Three tests passed in a temporary copy with the template contract intact. The pilot used no new server deployment. The next experiment addresses writes.

## Evaluating a single scenario

The starter health test retries a read after a simulated connection loss. For a write, test task creation where the first response is lost after commit. [Quick start](../README.md) · [Template E2E test](../templates/product/e2e/health.spec.ts)

1. Give both instruction sets identical requirements, code, model and budget. Compare the original seven roles from 0.2 with the same roles plus entries 3, 6, 7, 10 and 11. Use known outcomes to score.
2. Wait for commit in the test service, then withhold the response. Retry with the same key and also send two concurrent requests. Each case should create one object and one domain creation record. Exercise the confirmed-write case explicitly.
3. Check an intentional new creation with a new key, an existing key with different content and the same key from another user. Include an old client and an incompatible API response. Check keyboard retry and focus restoration.
4. Compare detected seeded defects, false findings, missed criteria, assignments, time and tokens. Include a clean control for false positives.

| Setup | Extra assignments | Expected value | Risk and review trigger |
| --- | --- | --- | --- |
| Original seven roles | 0 | Minimal coordination | Retry coverage may stop before writes. Keep this setup if added instructions fail to improve detection |
| Seven roles with updates | 0 required | Visible test gaps and contract changes | More context. Scope instructions by risk and measure cost |
| Separate explorer or contract reviewer | Up to two per affected task | Independent dependency map or compatibility check | Repeated reading and duplicate findings. Require an independent result if the updated seven-role setup misses a class of errors regularly and specialization catches it at acceptable cost |

Cost, duration and quality effects await this experiment. Solo may record self-checks. Auto delegates independent review according to risk. Team retains required stage assignments.

## When to add roles

| Supporting role | Trigger | Output and limits |
| --- | --- | --- |
| `broccoli_explorer` · read-only | Unknown operation owner or multiple implementations or entry points at discovery or diagnose | Call map with files, symbols, writes, tests and gaps. Architect owns design. Entry 2 suffices for a local change |
| `broccoli_contract` · read-only | Public schema changes and an independently updated client, external consumer or MCP tool depends on it | Client × server version matrix, mismatches, migration and expected test. QA runs behavior checks. For one client updated in sync, start with entries 7 and 9 |

Use [scope-based skills](../.agents/CONTEXT.md#task-scopes) for Rust, React and Playwright. If different agents own backend and client edits, the lead assigns one shared schema owner and agrees on a compatibility test up front.

## Provenance and limits

The targeted search used `subagents`, `"agent roles"`, `claude-code agents`, `codex agents` and `ai agents collection` with `stars:>10000 archived:false`, then checked known projects directly. Inclusion required available role source, a concrete Broccoli use case, separable instructions and a verifiable result.

GitHub `stargazers_count`, `archived`, default branch SHA and tree were checked for nine repositories. Git hashes of 42 files were verified, including an empty TOML, nine LICENSE files and one NOTICE. Sources were inspected as text without executing plugins, hooks or commands. The listed license applies to the repository root. Check file-specific attribution, exclusions and terms before adapting content.

## Update and rollback

- `pnpm roles:check` validates TOML, permissions, bidirectional references and [notice](../.agents/licenses/) digests. BroccoliHarness also checks original bytes by SHA-256 and Git blob. Products contain local roles, metadata and notices.
- `pnpm roles:updates` compares Git blobs on the default branch and root LICENSE, NOTICE and COPYING against the pinned revision. Changes to unrelated agents need no review. `--json` reports source ID, roles, path, revisions and status. Supply a read-only GH_TOKEN for a higher limit if needed.
- Exit code 0 means a match, 2 means changed or missing, and 1 means a local or GitHub check failed. Errors take precedence in mixed results. Requests read repository metadata and leave task contents local.
- [GitHub Actions](../.github/workflows/skill-updates.yml) checks skill and role sources independently every Monday at 07:17 UTC and on request after publishing the workflow on the default branch. Review changes from the report. Updates remain manual.

### Upgrading

1. Inspect the parent diff and history. If missing, check where the file moved and who moved it. Review attribution, licenses, dependencies, commands and permissions at the target SHA. Compare with `vendor/roles/<id>.orig` as text.
2. Adapt relevant changes in each named TOML, keeping permissions and Broccoli commands. Update `# parent:` comments and `roles.<role>.parents` descriptions. Record the decision if a change does not apply.
3. Save the original bytes. Update `sources.<id>` in the registry. Verify commit, blob with `git hash-object --no-filters <file>` and SHA-256 with `shasum -a 256 <file>`. If the license changes, review related sources, notice and noticeSha256. The historical survey retains its original links.
4. Run both role checks, a focused pilot and `pnpm check:ci`. Record the version. Use [broccoli-adopt](../.agents/skills/broccoli-adopt/SKILL.md) for existing products. Roll back the TOML, registry, notices, originals and runner as a consistent set.
