# Candidate evidence preflight

[Proposal](proposal.md)

Inspect regular files in the isolated snapshot before install in both verification runtimes. Check selected npm scripts and workspace ownership for literal Vitest and Playwright tests. Skip ambiguous dynamic discovery, custom runners and shared batches. Preserve the final matcher, cache identity and report schema. Reuse preflight failure handling so repairs can be retried. Test both blockers, selection and the independent pass gate. Removing the early check restores late diagnostics.
