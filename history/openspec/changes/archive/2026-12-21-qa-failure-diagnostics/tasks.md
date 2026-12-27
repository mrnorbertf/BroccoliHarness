## 1. Capture and retry

- [x] 1.1 Capture bounded QA check and cause in a private local retry record. Preserve the existing verdict and report behavior when either field is unavailable.
- [x] 1.2 Validate the originating attempt and replay controls before dispatch. Start a fresh run, scope correction to implementation, and require independent evidence for the original check against the new candidate.

## 2. Validate and document

- [x] 2.1 Add runnable scenarios for capture and privacy, a fresh retry with and without proof of correction, and stale controls with legacy report compatibility.
- [x] 2.2 Document local retry usage and check that reports preserve the nine first-attempt controls and identify assisted retries.
