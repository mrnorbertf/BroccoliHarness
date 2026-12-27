# harness-integrity Specification

## Purpose
Keep generation reproducible, enforce workflow order, and make the starter flow accessible.

## Requirements

### Requirement: Controlled generation
The generator SHALL copy the agreed source files and write only the declared generated artifacts.

#### Scenario: Local additions
- **WHEN** Agent directories contain local files outside the manifest
- **THEN** Those files stay out of the product, and the shipped roles and skills work

#### Scenario: Invalid requirements
- **WHEN** A harness specification is invalid
- **THEN** Strict validation at the repository root stops CI before product checks

### Requirement: Workflow order
The workflow SHALL preserve v1 history, enforce stage order, and check assignment completion.

#### Scenario: Route change
- **WHEN** Diagnosis identifies a new feature
- **THEN** The lead can start the feature route with the same ID and history, repeating discovery and requirements

#### Scenario: Verification
- **WHEN** In Team, QA checked a different revision or the lead still has an open assignment
- **THEN** The transition is rejected until current work is complete

#### Scenario: Events and errors
- **WHEN** The client supplies a full agent path and a corrupt task exists beside a valid one
- **THEN** The CLI and monitor distinguish agents and show the valid task separately from the read error

### Requirement: Accessible setup
The wizard and client SHALL support keyboard use and operation without downloading a guide.

#### Scenario: Style selection
- **WHEN** The domain differs in case or the reference text blends into the background
- **THEN** Domain matching succeeds and the applied palette stays legible

#### Scenario: Skip and retry
- **WHEN** The user skips the download and checks the API by keyboard after a connection loss
- **THEN** The brief is saved locally, focus stays on the button, and repeated submission is blocked while pending

### Requirement: Independent agent failure evaluation
Harness CI SHALL exercise the generated workflow and report false acceptance and valid delivery separately using independent checks.

#### Scenario: Faulty deliveries are measured
- **WHEN** a simulated agent submits incomplete work, weakens a test, invents a review, loses a requirement on resume or reuses stale evidence
- **THEN** CI checks the workflow outcome and independently detects each fault, failing on unexpected outcomes or infrastructure errors

#### Scenario: Valid deliveries survive interruption
- **WHEN** a Solo task is completed directly or after a fresh session restores missing coverage
- **THEN** both candidates pass independent behavior checks and reach Done without extra developer actions

### Requirement: Proportionate Solo execution
The lead SHALL select the route and mode after inspection, respect an explicit mode, and avoid self-assignment for routine Solo work. The harness SHALL preserve verification and delivery checks.

#### Scenario: Compact Solo keeps evidence and recovery
- **WHEN** a small local Solo task starts, pauses and resumes
- **THEN** it can deliver without self-assignment, with its original scenario checks and verified revision intact

#### Scenario: Higher risk retains planning
- **WHEN** the work requires explicit roles, a custom route or design evidence, or expands into an earlier stage
- **THEN** the required planning steps and checks are available and enforced
