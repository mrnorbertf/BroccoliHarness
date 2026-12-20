## User path

A developer writes a normal test named `[add-task] Reject blank titles`. An agent can do this while implementing the request. No extra command, checklist or service is required. Use the exact scenario heading from the task delta when one exists. A small application change with no delta needs one passing test tagged with the ID. Rust uses an equivalent function name. Free-form notes and planning are unchanged.

## Verification

Retain the scenario list across implementation and verification. Read only the matching active or archived OpenSpec change. Reject ambiguous or changed inputs. Require results on new application work or matching scenarios, leaving legacy checkpoints and ordinary documentation alone. Capture passing names inside the existing verification run. Collect only task-specific titles, not logs. Match on the current candidate before allowing reuse or delivery. Manual observations must be explicit and visible, never suppress failed checks, and be resubmitted for a new attempt.

Test names establish the declared link. They cannot establish assertion quality or protect against a project deliberately falsifying its own runner. Separate negative evaluations address those risks.

## Compatibility

Keep the existing checkpoint version and optional evidence fields. Update the shared modules together. Custom runners can use explicit manual observations if native results are unavailable. Restore the previous runner set together to roll back and repeat verification on changed candidates.
