[Proposal](proposal.md)

Limit the change to the [registry client](../../.agents/cli/src/registry.rs) and the upstream job in `.github/workflows/skill-updates.yml`. Keep curl configuration on standard input with no token in arguments or inherited environment. Run a local regression with synthetic values and dispatch both matrix jobs on the pushed main revision.

Update release links and preserve direct resume from 0.9.0 in both upgrade paths. Run full verification, install the packaged CLI outside the checkout and check the inventory and digests before publishing. Stop for failing checks. Restore the previous CLI and checkout together if necessary. No database migration is required.
