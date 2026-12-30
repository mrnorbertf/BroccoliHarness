# Technical design

[Proposal](proposal.md)

Both CLI engines use the registered task path and marker to authorize cleanup. After archiving evidence, estimate allocated bytes with du without following symlinks. A missing estimate must not block cleanup.

Save the token, branch, base and tip in a local pending receipt before Git removes the checkout. Retry only matching pending operations. Recheck ancestry and checkout ownership before deleting the exact local ref with an expected old value. Never infer ownership from a historic branch name. A changed tip invalidates the receipt. Keep remote refs and shared caches intact.

The checkpoint schema and generated file inventory remain unchanged. Older clients ignore pending receipts. For rollback, retain pending branches for manual review.
