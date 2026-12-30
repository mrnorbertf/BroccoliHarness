# Select existing CI steps

[Proposal](proposal.md)

Use the native and JavaScript product check runners. Recognize package scripts named `test:module:<slug>:<unit|contract|browser>` in standard npm CI or pnpm check and CI extensions. Use the existing step objects and preserve order, reporters and timing labels. Reject invalid selectors, empty matches and incomplete registration before running a subset. Derive the combined set from the full inventory without introducing a second manifest.

Expose `check-runner product module <slug|--all> [kind]`. Each script owns its setup and uses a private temporary directory supplied in `BROCCOLI_FIXTURE_DIR` for mutable state. Clean up after each step even on failure. Do the same during normal CI. This is cooperative fixture isolation, with no sandbox or automatic port allocation.

Test both runtimes at the command boundary with two modules and a build sentinel. Compare the union against full CI. Standard checks, approval and verification selection remain unchanged. Reverting the selector leaves ordinary project scripts in their original inventory.
