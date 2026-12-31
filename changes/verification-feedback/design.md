# Verification feedback in the local baseline

[Proposal](proposal.md)

Derive a separate cohort field from existing histories. Match pending failures by action and series membership, using report-local ordinals only. An explicit cause prefix on a recovery note describes the latest failure. Otherwise use unambiguous structured signals or unknown. Require two distinct episodes before suggesting a regression check.

Use interval unions for delivered wall time and retry runtime. A failed retry stays in the same episode until success. Count only the current outer runtime, even for reusable checks. Missing measurements invalidate the corresponding average. Preserve existing fields, inputs and project templates. Reverting the report extension needs no migration.

Exercise both scenarios through the Node command from isolated Rust fixtures, then inspect real checkpoint coverage locally. Full CI covers the remaining contracts.
