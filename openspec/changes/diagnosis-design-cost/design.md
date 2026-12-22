## Context

The planner selects stages. The live runner launches sessions. The reporter needs both the trial policy and the model that performed each session.

## Goals / Non-Goals

Isolate the effect of planning choices. Keep existing routes, permissions, grading and default planner behavior. No cache or live benchmark is required for implementation.

## Decisions

Share model selection between preview and start. Apply it after stage selection so a model choice cannot add or remove owners. Pass the reproduction, relevant paths, constraints and evidence references forward. Reopen changed or missing evidence and retain each owner's required output.

Match trials by policy and existing controls. Validate session labels against their stage before pricing usage. A single trial rate would misprice mixed runs. Interpret historical single-model records under their original controls.

## Risks / Trade-offs

Compact context can omit evidence. Keep required checks and refresh stale references. Missing usage prevents a total estimate. Preserve that uncertainty.

## Migration Plan

Omit the planning option to restore default plans. Retain report readers for historical and mixed trials.
