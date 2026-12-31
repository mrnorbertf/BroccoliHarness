# Verify the candidate

[qa](../../../.codex/agents/qa.toml) owns `verify`.

**Inputs** — Candidate, requirements, profile, and rollback plan.

Run applicable docs/operations.md checks. For UI test visually and by keyboard. For improvements repeat the baseline. Use reviewer for material risks within permissions. The lead collects results and runs `pnpm workflow verify` with evidence.

Match the available skills to the diff. On scope changes run `pnpm workflow skills verify SCOPE`. Save focused evidence with the stage result. For UI compare the [design system](../../CONTEXT.md#design-system) and record screen sizes, keyboard, states, network failure, and reduced motion with `--ds`. Read all routed UI skills in full. Follow the design system JSON contract for `--ds`. Inspect the current narrow and wide screenshots and exercise the changed flow through its actual outcome and recovery. Block on defects or missing evidence.

Give [contract](../../../.codex/agents/contract.toml) both API versions and the client list. The [reviewer](../../../.codex/agents/reviewer.toml) independently checks criteria and implementation. When blocking, contract and reviewer identify the criterion, check, and cause. Say which observation is missing or describe what the candidate actually did and how it differed from the criterion. Keep uncertain findings explicit and follow existing approval requirements. QA verifies service-side effects, including retry after commit. Record unproven criteria. The lead reviews results before CI.

For work that can outlive its original decision, the reviewer must [trace state and access](../../../docs/adaptive-runtime.md#review-effects-after-a-wait) after each wait and before applying the effect. Require controlled ordering for relevant risks such as stale settings and revoked access. Record the guard, observed effect count and a passing control in the review result. The lead must resolve missing evidence before accepting the affected path.

In Team mode, check known gaps once on the green candidate before assigning verification. Share the same observations, revision and remaining gaps with each verifier. Each owner assesses the candidate independently.

Before assigning QA, share `pnpm workflow handoff ID --qa` for current scenario evidence and gaps. For [targeted recovery](../../../docs/adaptive-runtime.md#qa-evidence-and-targeted-recovery), return missing evidence to verify and confirmed defects to implement. Investigate uncertain findings first. Repeat independent review and isolated verification with `--full`.

For linked changes, inspect `pnpm artifacts graph ID` in the task tree. Check that the design addresses the proposal and that the UI follows the approved UX states. A valid graph proves linkage only.

Check the [scenario evidence](../../../docs/harness.md#scenario-evidence) against the actual assertions. Record manual observations as supplementary evidence. Require matching automated results. Check [application proof](../../../docs/application-proof.md) and [local acceptance history](../../../docs/acceptance-integrity.md). Never turn a missing automated test into a manual claim.

Compare each attempt’s selected groups with the initial verification plan. Account for narrower or broader changes and keep every agreed scenario covered.

Inspect the [report](../../../docs/harness.md#workflow-reports) from each verification attempt. Match the screenshots and annotations to the acceptance criteria. Explain missing evidence and repeat affected checks when needed.

**Exit** — Confirm mandatory scenarios and successful [risk-based verification](../../../docs/harness.md#verification-levels). Require full CI for integration and release. Record command, revision, environment, results, and gaps. Fix failures and verify again.

For a new or substantially revised journey, follow [independent review](../../../docs/design-delivery.md#independent-review). Give a separate evaluator only the goal and starting data before sharing routes or test steps. Block on unresolved visual defects, missed outcomes or a required hint. Record wrong turns and a regression case. Use the calibrated controls when changing the review method.
