## Context

`scripts/mode-evals.mjs` runs the held-out check before independent QA. On an explicit QA decline it retains the failure classification in the attempt row. Trial workspaces are disposable and the coordinator alone handles grading and workflow commands.

## Decisions

- Capture the failed check and cause from the current QA response using an explicit first-line format and fixed vocabularies. Treat absent, malformed, or unsafe values as unavailable. Keep the codes in the private local attempt record outside the trial workspace and regular report. Retain only safe bounded fields, with no transcript or command output.
- Bind the record to an eligible failed attempt and the existing task, input, shared prompt, grader, model and effort fingerprints, plus mode. Validate against the fresh trial's setup before dispatch. Require an actionable check for an assisted retry. An unavailable cause can remain unavailable.
- Keep the usual fresh fixture and stage boundaries. Supply the scoped check and available cause only to implementation. Give fresh QA a neutral check derived from the record and require evidence from QA that it actually checked the current candidate. Keep the previous verdict, prior rationale, and peer verdicts out of verification prompts.
- Preserve existing verdict classification and report compatibility. Report assistance using metadata without diagnostic prose. Keep assisted runs identifiable alongside the original nine first-attempt controls. Require the originating failed row when reporting a retry as accepted. Full isolated verification, delivery, and any independent reviewer still apply.

## Trade-offs

Limiting the diagnostic to two fields can discard useful detail. Record that loss as unavailable and leave ordinary replay available. Scope and privacy checks apply when both capturing and reusing diagnostics.

## Rollback

Stop supplying retry records to return to ordinary replay. Existing reports remain readable and require no migration.
