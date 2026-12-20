## ADDED Requirements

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

#### Scenario: Authority or source changes
- **WHEN** permission expires or a source changes before an action
- **THEN** the guide requires a fresh access decision and prevents stale approval from creating a task

#### Scenario: Optional features
- **WHEN** a product adds memory, voice, background triggers or a new channel
- **THEN** the team can find controls for consent, revocation, retention, visible status and tests in the generated guides
