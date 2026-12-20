# Choosing a model for an assignment

Start with the role and its usual assignment. Score unusual work using the rubric below. These defaults are a starting point for Broccoli projects using [Codex subagents](https://developers.openai.com/codex/subagents/). Adjust the thresholds using your own project results.

## Defaults

| Role | Model | Effort | Score¹ | Typical assignment |
| --- | --- | --- | --- | --- |
| explorer | `gpt-6-luna` | `high` | 0+1+0 | Find verifiable call sites and tests |
| analyst | `gpt-6.2-sol` | `medium` | 1+1+0 | Turn a known scenario into acceptance criteria |
| implementer | `gpt-6.2-sol` | `medium` | 1+0+1 | Implement a local change using an example and verify it with a test |
| qa | `gpt-6.2-sol` | `medium` | 0+1+1 | Reproduce a scenario from steps and verify the outcome |
| lead | `gpt-6.2-sol` | `high` | 1+2+1 | Reconcile agent findings and accept a stage |
| contract | `gpt-6.2-sol` | `high` | 1+2+1 | Compare API, schema and client changes |
| release | `gpt-6.2-sol` | `high` | 0+2+2 | Check release readiness and recovery against an existing plan |
| architect | `gpt-6.3-astra` | `high` | 2+2+1 | Choose among designs spanning several modules |
| reviewer | `gpt-6.3-astra` | `high` | 1+2+2 | Independently check access boundaries or write retries after failure |

¹ Add **uncertainty + scope + impact of an error**. Score the individual assignment, including the impact of a wrong conclusion in read-only work.

| Points | Uncertainty | Scope | Impact of an error |
| --- | --- | --- | --- |
| 0 | Exact procedure available | One piece of code | Fact is easy to verify again |
| 1 | Choose an established approach | Two connected components | Reversible defect or rework |
| 2 | Unknown cause or conflicting requirements | Several boundaries or systems | Data loss, access violation or failed release |

- **0–1**. Luna high suits narrow fact-finding. Use at least Sol medium for edits or independent decisions.
- **2**. Use Sol medium for routine implementation and testing.
- **3–4**. Use Sol high to analyze relationships and edge cases.
- **5–6**. Use Astra high for complex decisions with costly errors. Set a verifiable criterion and arrange an independent check.

If impact scores 2, use at least Sol high. A small copy edit following an example scores 0+0+0 for implementer and stays at Sol medium. A duplicate payment with an unknown cause scores 2+2+2 and calls for Astra high and separate review. If facts are missing, reproduce first. Increase reasoning effort after a failed attempt when the agent missed a connection between facts. Address environment failures separately.

## Applying the defaults

The [role TOML](../.codex/agents/) sets `model` and `model_reasoning_effort`. These take precedence over spawn parameters in Codex. The score guides the lead. Model switching and cost decisions happen in the client. `lead.toml` applies when invoking `broccoli_lead`. Choose the main chat model in the client, including for Solo.

If the score exceeds the role's usual score, assign the difficult decision to a suitable role with the same access constraints. For example, architect investigates a race and plans the check, implementer makes the local fix, and reviewer checks the result. If the same role needs a different model, agree on the new pair in the project before the next launch. Keep the shared TOML stable during parallel work.

Verify that the client offers the pair. In a product, replace both values or remove both lines to inherit defaults. Run `pnpm roles:check` to catch incomplete pairs, empty IDs and unknown effort levels. The client determines model, effort and plan availability. Verify the settings on the next role invocation. Preserve the [Solo, Auto or Team mode](../.agents/CONTEXT.md) and role restrictions when changing the pair.

For another provider, map task classes to its models using the same examples. Reasoning levels across families use different scales. For image analysis, consider a separate Terra trial on screenshots with known defects.

## Comparing costs

Compare **cost per accepted result** under the same quality criteria and time limit. For a text API without cache writes, calculate the request cost in USD as follows.

```text
(uncached input × input price + cached input × cache read price + output × output price) / 1,000,000
```

Use non-overlapping token counts and prices per million. Count all billed output, including reasoning, once. Add tool costs and cache writes where applicable. Use the rate and context length for each call.

The example uses [OpenAI API prices](https://developers.openai.com/api/docs/pricing/) recorded on December 20, 2026, for Standard Short, 20,000 input tokens and 2,000 output tokens, with no cache or tools. For Codex subscriptions, use the credits reported by the client.

| Model | Input, $/million | Output, $/million | One call |
| --- | ---: | ---: | ---: |
| GPT-6 Luna | 0.10 | 0.50 | $0.003 |
| GPT-6.2 Sol | 2 | 10 | $0.06 |
| GPT-6.3 Astra | 8 | 40 | $0.24 |

Sum all attempts, including subagents, failures, checks and rework. Divide by accepted tasks and exclude options with zero accepted tasks. For example, 10 Sol calls and 2 additional Astra calls for 9 accepted tasks cost (10 × $0.06 + 2 × $0.24) / 9 = $0.12 per result. Actual usage depends on reasoning effort and step count.

In a pilot, compare the current pair with the nearest lower-cost pair on identical tasks, revision and permissions. Record first-attempt acceptance, missed critical errors, time and cost. Exclude any option that misses critical errors or fails mandatory criteria. Choose the lowest cost among options with comparable acceptance and acceptable time. Record any missing cost data.
