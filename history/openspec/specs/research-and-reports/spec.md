# research-and-reports Specification

## Purpose

Help agents find comparable products and give owners a local record of agent outcomes and verified product behavior across attempts.

## Requirements

### Requirement: Select research sources
The harness and generated projects SHALL offer two independently selectable research skills with pinned sources and notices.

#### Scenario: Compare alternatives
- **WHEN** the analyst selects both search and analog research at collect
- **THEN** the workflow lists both skills and the instructions connect source discovery to evidence-based comparison

#### Scenario: External integration unavailable
- **WHEN** a requested runtime is absent
- **THEN** the agent uses available authorized sources and reports gaps without silently installing software or accessing private sessions

### Requirement: Inspect workflow outcomes
The lead SHALL be able to regenerate a task-local Markdown report showing agent outcomes, verification results and available visual evidence.

#### Scenario: Product verification
- **WHEN** verification runs the starter keyboard recovery checks
- **THEN** the report links local screenshots in scenario order with actions, expectations and observations at both viewport widths

#### Scenario: Retry after failure
- **WHEN** verification fails or is retried without captures
- **THEN** each verification result remains distinct and missing screenshots are explicit

#### Scenario: Legacy or research task
- **WHEN** a task has no visual evidence
- **THEN** its history remains reportable without changing its checkpoint or claiming product verification
