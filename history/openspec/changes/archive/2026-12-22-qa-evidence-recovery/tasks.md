## 1. Coordinator

- [x] 1.1 Handoff owner implements bounded current evidence, lead attribution and gaps. Test stale edits, failed refresh, privacy and old records under `[qa-evidence-recovery] QA handoff reports current criterion evidence and gaps`.
- [x] 1.2 Workflow recovery owner records the failed attempt and routes evidence refresh through verify. Reject stale approval and focused-only delivery under `[qa-evidence-recovery] Missing evidence reopens verification on the same task`.

## 2. Evaluation

- [x] 2.1 Adapter owner validates the explicit criteria file against fresh observations and unchanged controls. Test targeted supplemental probes, gaps, mismatches and historical reports under `[qa-evidence-recovery] Live mode evaluation uses trusted checks and preserves existing fingerprints`.
- [x] 2.2 Live evaluator owner implements one in-place continuation using the coordinator transitions. Test retained effort, unchanged planning, fresh prompts, stale identity rejection and successful isolated verification under `[qa-evidence-recovery] A verified defect reopens implementation and invalidates approval`. Also exercise evidence-only recovery and exhaustion.

## 3. Integration

The lead records generated-project compatibility, independent review, and full isolated CI in the workflow for the frozen candidate revision. These delivery gates are tracked in the workflow.
