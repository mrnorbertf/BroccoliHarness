## Context

A handoff can repeat the same guidance while the candidate, active stage and outstanding evidence change. Repeat checks also pay for build artifacts and fixture generation. Decisions, test results and working directories remain specific to each attempt.

## Goals / Non-Goals

Reduce repeated reading and preparation. Keep approval limits, workflow roles, current-stage contracts, independent verdicts, exact candidate verification and the full integration gate. No shared product source cache or model response cache.

## Decisions

- A client retains one bounded task context and presents its fingerprint on handoff. Recompute identity from task, scope and applicable inputs. Return fresh references on a miss and a reuse indicator on a match. Keep stage, attempt, revision and evidence separate. Preserve legacy consumers. In evaluation, use the same mechanism in memory for the supplied brief and guidance. Supply only bounded declared source context, refresh after edits and isolate each verifier from peer decisions. Record hashes, reuse and measurements without persisting source. Keep separate design and implementation sessions.
- Schedule prior failures first while keeping independent heavy checks eligible for concurrency. Retry hints influence ordering only. Require successful results for every final lane on the candidate.
- Opt in to compatible task-local Cargo build artifacts. Use isolated runs and cold builds for missing or unsafe inputs. Rerun verification even on a hit.
- Fingerprint synthetic fixture inputs and the generator. Validate the immutable seed before copying into a fresh writable run directory. Regenerate on corruption or changed inputs.

## Risks / Trade-offs

Bounded context can omit details. Recipients can inspect the current files as needed. Prompt reuse indicators describe application reuse only. Measure provider token counts separately. Repeating the same three historical tasks with fixed briefs, grader, model and effort across modes controls for task selection, though cache and scheduling effects limit conclusions. Retain failed attempts and unknown metrics. Check stale scope, peer verdict leakage, failed final lanes, cross-task artifacts and fixture mutation explicitly.

## Migration / Rollback

Keep checkpoint formats compatible. Drop client context and scheduling hints, disable Cargo reuse and regenerate disposable synthetic inputs to return to cold operation. No product migration is required.
