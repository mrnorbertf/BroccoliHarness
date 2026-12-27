# qa-recovery Specification

## Purpose

Give QA a bounded record of the criterion evidence available for the current candidate revision. Resume the same task at the stage that can resolve a verified defect or missing evidence while retaining prior effort and requiring fresh delivery approval.

## Requirements

### Requirement: Revision-bound QA handoff

The workflow MUST provide QA with a bounded view of the declared acceptance criteria before verification. Each criterion MUST expose current-revision evidence and its source or an explicit gap. The workflow MUST label lead-supplied observations distinctly and exclude stale evidence, private notes, and peer verdicts from the evidence supplied to QA.

#### Scenario: QA handoff reports current criterion evidence and gaps

- **WHEN** a live task reaches verification with a current check result, a lead observation, an uncovered criterion, and stale, private, or peer-verdict inputs
- **THEN** the QA handoff lists the current result with its source, identifies the lead observation as such, marks uncovered criteria as gaps, and omits the stale, private, and peer-verdict inputs

#### Scenario: Live mode evaluation uses trusted checks and preserves existing fingerprints

- **WHEN** the live mode evaluator runs a task against the candidate through its trusted check adapter, with a passing check for one criterion and only an agent assertion for another
- **THEN** the workflow attributes evidence to the adapter's observed check and reports the assertion-only criterion as a gap
- **AND** historical reports remain readable and existing attempt fingerprints still match the same historical inputs

### Requirement: Targeted verification recovery

The workflow MUST retain the task identity, relevant prior work, and failed effort during recovery. It MUST route missing evidence to verification and a confirmed behavior defect to implementation. Delivery after recovery MUST require fresh independent review and successful isolated full CI for the current revision.

#### Scenario: Missing evidence reopens verification on the same task

- **WHEN** verification identifies a missing criterion result and the candidate behavior has no confirmed defect
- **THEN** the task resumes verification with the same identity and candidate, retains the failed attempt and its effort, and identifies the missing criterion
- **AND** prior approval, or supplying the missing result without fresh independent review and isolated full CI, cannot authorize delivery

#### Scenario: A verified defect reopens implementation and invalidates approval

- **WHEN** a trusted check confirms a behavior defect during verification
- **THEN** the same task returns to implementation with the affected criterion and retains the failed attempt and its effort
- **AND** approval and CI from before recovery cannot authorize delivery
- **AND** delivery succeeds after the fix provides current criterion evidence, fresh independent review, and passing isolated full CI

### Requirement: Team precheck in matched evaluation

The matched cohort MUST accept `--team-precheck` only with `--recover --criteria --probe`. With the policy enabled, Team MUST collect trusted supplemental evidence once for known gaps on a green candidate before its first verification assignment. Only valid evidence for the same candidate revision MUST be accepted.

#### Scenario: Team collects trusted gaps before dispatching verification

- **WHEN** an enabled matched cohort reaches a green Team candidate with known criterion gaps before the first verification assignment
- **THEN** the runner performs one trusted supplemental check pass for those gaps and includes only valid evidence for that same revision in the handoff
- **AND** verification and independent review still proceed through their assigned owners and ordinary gates, with recovery recorded only if it actually occurs
- **AND** missing or invalid results remain gaps without repeating the same evidence attempt on that revision
- **AND** a confirmed defect follows existing implementation recovery with fresh evidence and approvals for the changed candidate
- **AND** Solo and Auto collect missing evidence through the existing reactive path
