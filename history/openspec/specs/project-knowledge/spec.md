# project-knowledge Specification

## Purpose

Evaluate reuse of scoped planner inputs while preserving access checks, current evidence and source selection across project changes.

## Requirements

### Requirement: Scoped project knowledge parity

The planner SHALL support comparing an opt-in, local, revision-aware index of project knowledge with its existing scoped discovery. Indexed selection SHALL honor the same scope, stage, ordering, eligibility and context budget rules. The index SHALL be limited to discovery inputs and SHALL exclude full plan results, prior agent answers and acceptance evidence.

#### Scenario: Compare knowledge through the real planner

- **WHEN** the planner runs with and without the index for identical project state and request inputs, covering distinct scopes and stages with eligible and ineligible skills, project guides, reviewed lessons and references
- **THEN** both paths return identical selected skills, per-stage skills, and ordered source paths and excerpts within the existing budgets
- **AND** the default planning path continues to work without index setup in the harness and a generated project

### Requirement: Fresh and authorized project knowledge

The indexed planner SHALL scope reuse to the checkout, repository revision and request scope. It SHALL check current working-tree inputs and access on each request and use current discovery when reuse is unsafe. Existing path and content exclusions and reviewed lesson evidence checks SHALL still apply. Index data and benchmark output SHALL exclude secrets and private notes.

#### Scenario: Repeat planning after project or access changes

- **WHEN** an index is populated and an otherwise identical request follows a guide or reference edit, addition or deletion, a skill registry or reviewed evidence change, or a change in path eligibility or read access, including changes while the commit stays fixed
- **THEN** the indexed result matches discovery against the current checkout, including current excerpts and removal of stale or ineligible sources
- **AND** another checkout or scope cannot recover those entries through index reuse
- **AND** seeded private or secret fixture material is absent from index contents, plan output and benchmark records

### Requirement: Measured adoption decision

The trial SHALL measure both paths under the same representative conditions before any decision to enable indexing by default. Adoption SHALL require demonstrated output parity and a measured net benefit that justifies index maintenance.

#### Scenario: Evaluate adoption with reproducible measurements

- **WHEN** scoped discovery and the index are benchmarked on the same machine and project inputs through the real planner, with at least three repetitions per condition
- **THEN** the report records the revision, workload and environment, parity checks and elapsed time for discovery, cold index setup plus planning, warm repeated planning and planning after a refresh-triggering change
- **AND** the report states the adoption decision and its evidence, with default discovery retained when parity or net benefit is unproven
