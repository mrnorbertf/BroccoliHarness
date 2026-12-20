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
