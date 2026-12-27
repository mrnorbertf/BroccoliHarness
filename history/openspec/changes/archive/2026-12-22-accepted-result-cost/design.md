# Design

## Context

`mode-evals` already builds the shared task brief, fingerprints evaluation inputs and records delivery evidence. A plain run can reuse the evaluation inputs and independent checks while omitting workflow setup and transitions.

## Decisions

- Match evidence by case and fingerprints of inputs, common prompt and checks, with the same model and effort. Keep arm-specific instructions outside the common prompt hash.
- Run the grader externally against the original fixture and the candidate. A baseline that does not show the expected failure cannot support acceptance. Run any permitted correction against the same checks and retain the original effort.
- Compute primary acceptance from the common checks. Report workflow delivery independently against the evidence for the delivered candidate. Retain invalid and failed attempts with their outcomes and available costs.
- Keep usage categories as reported by the client and preserve unknown totals when required observations are missing. Treat credits and billed amounts as distinct measurements.

## Risks / Trade-offs

Comparison depends on fixed grader inputs and isolation. Fingerprint the inputs used by each matched run and keep private fixtures and traces outside tracked files.
