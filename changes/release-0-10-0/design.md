# Release 0.10.0

[Proposal](proposal.md)

Update package metadata, installation links and the changelog together. Keep Rust adoption and upgrade aligned with the JavaScript installer. Limit workflow resume to direct upgrades from 0.9.0. Verify preview, byte preservation and refusals for busy and ineligible checkouts. No API or database migration is required.

Publish only after full CI, a clean offline install, an upgrade from 0.9.5 and a comparison of the CycloneDX components with the locked dependencies. Verify the tag and all remote asset digests before retrying interrupted uploads. Stop on any mismatch. Restore the prior CLI and backed-up checkout together for rollback.
