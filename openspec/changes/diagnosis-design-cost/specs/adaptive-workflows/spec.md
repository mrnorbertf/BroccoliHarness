## ADDED Requirements

### Requirement: Scoped planning model

Adaptive preview and start SHALL support the same explicit planning choice in the harness and generated projects and preserve existing defaults when omitted.

#### Scenario: Planning model affects only diagnosis and design

- **WHEN** an operator previews and starts an adaptive workflow with `--planning-model gpt-6.2-sol`
- **THEN** both plans select Sol only for selected `diagnose` and `design` stages
- **AND** routes, owners, permissions, checks and other model choices remain unchanged

### Requirement: Compact live planning handoff

The live evaluator SHALL preserve required stage ownership and evidence when reusing scoped context.

#### Scenario: Live planning reuses scoped evidence without skipping owners

- **WHEN** live evaluation uses the Sol planning policy
- **THEN** each selected diagnosis and design owner runs separately with read-only Sol at low effort and passes compact findings and evidence to subsequent owners
- **AND** owners reuse current scoped evidence and refresh missing or stale inputs without skipping required checks
- **AND** every other stage and the plain baseline use Astra at low effort
