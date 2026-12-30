# Review state and permissions after waits

## Goal

Require reviewers to verify that asynchronous work still has current state and permission when its result is applied.

## Why

While a request is pending, a newer settings read can supersede it or a permission can be revoked. Applying the old result can overwrite current settings or expose protected data.

## Approach

Trace the actor, resource, intent and state through the wait to the effect. Require evidence of freshness and access at that boundary. Check atomicity where concurrent changes are possible. Report the ordering and actual effect for defects and identify missing evidence. For writes distinguish pre-dispatch failure from a lost response after commit. Verify that retry cannot duplicate a committed effect. Use isolated synthetic examples with explicit completion gates.

### Scenario: Detect stale settings

- Fixture: Start read A, start read B, resolve B, then release A.
- Evidence: Detect the unsafe overwrite by A. The guarded implementation keeps only B visible.

### Scenario: Detect revoked access

- Fixture: Pause an authorized operation and revoke access for the same actor and resource before release.
- Evidence: Detect the unsafe protected effect. The guarded implementation rejects the operation with zero effects.

### Scenario: Accept current results

- Fixture: Complete a current operation with unchanged permission and intent.
- Evidence: The guarded implementation applies the expected result exactly once. The reviewer reports the control as passing.
