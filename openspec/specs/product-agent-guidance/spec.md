# product-agent-guidance Specification

## Purpose

Give every generated project a shared standard for product agents and make it discoverable for AI work with or without MCP.

## Requirements

### Requirement: Portable agent guidance
The harness SHALL ship local agent behavior and experience guides linked from the AI skill and product profile in every clean generation.

#### Scenario: Generated product without AI
- **WHEN** a team generates the default starter
- **THEN** the team can read the guides offline and the starter keeps its health contract and current dependencies

#### Scenario: Planned agent
- **WHEN** a profile enables agents
- **THEN** the team can specify one testable scenario, enabled capabilities, data and tool limits, failure handling and evidence while distinguishing planned and working features

### Requirement: Independent scope selection
The workflow SHALL select broccoli-ai once for ai or mcp on applicable stages without changing other scope behavior.

#### Scenario: Mixed scopes and resumption
- **WHEN** a generated workflow uses ai alone, mcp alone or both at implement, including on status after restart
- **THEN** it shows the same local AI skill once

#### Scenario: Unrelated work
- **WHEN** a workflow has no AI or MCP scope or reaches deliver or findings
- **THEN** it omits the AI recommendation

### Requirement: Observable application behavior
The standard SHALL distinguish user intent, model selection and operation authority and define acceptance for enabled capabilities.

#### Scenario: Confirmed action
- **WHEN** a team models a cited answer followed by task creation
- **THEN** the guide requires an inspectable source, a preview, validation of current access, one authorized result on retry and recovery after disconnect

#### Scenario: Evidence for a task
- **WHEN** a reader requests a task from an article
- **THEN** the guide distinguishes a stated deadline from an absent one and expects no review draft for a completed or explicitly unnecessary review
- **AND** the cited sentence must support the proposed action and any deadline, with no saved task or notification before confirmation

#### Scenario: Quality below threshold
- **WHEN** a team considers spending more on a model after an evaluation
- **THEN** the AI skill groups failures by scenario and criterion and tests instruction fixes before comparing higher reasoning effort with a more capable model
- **AND** the team runs each configuration at least twice on the same cases and counts fixes and regressions separately

#### Scenario: Authority or source changes
- **WHEN** permission expires or a source changes before an action
- **THEN** the guide requires a fresh access decision and prevents stale approval from creating a task

#### Scenario: Optional features
- **WHEN** a product adds memory, voice, background triggers or a new channel
- **THEN** the team can find controls for consent, revocation, retention, visible status and tests in the generated guides
