## ADDED Requirements

### Requirement: Team precheck in matched evaluation

The matched cohort MUST accept `--team-precheck` only with `--recover --criteria --probe`. With the policy enabled, Team MUST collect trusted supplemental evidence once for known gaps on a green candidate before its first verification assignment. Only valid evidence for the same candidate revision MUST be accepted.

#### Scenario: Team collects trusted gaps before dispatching verification

- **WHEN** an enabled matched cohort reaches a green Team candidate with known criterion gaps before the first verification assignment
- **THEN** the runner performs one trusted supplemental check pass for those gaps and includes only valid evidence for that same revision in the handoff
- **AND** verification and independent review still proceed through their assigned owners and ordinary gates, with recovery recorded only if it actually occurs
- **AND** missing or invalid results remain gaps without repeating the same evidence attempt on that revision
- **AND** a confirmed defect follows existing implementation recovery with fresh evidence and approvals for the changed candidate
- **AND** Solo and Auto collect missing evidence through the existing reactive path
