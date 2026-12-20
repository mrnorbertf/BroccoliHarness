# design-suggestions Specification

## Purpose
Suggest references from the product brief and adapt only the selected guide.

## Requirements

### Requirement: Suggestions for the scenario
During initialization, the agent and wizard SHALL suggest specific sites with links and explain how they fit the user's scenario.

#### Scenario: Different products
- **WHEN** The user describes a task planner or a store
- **THEN** The user sees a different set of three sites before any download or directory creation

#### Scenario: No selection
- **WHEN** The user has not selected a site
- **THEN** The agent waits without downloading. The terminal flow allows an explicit skip or cancellation

### Requirement: Download the selected guide
The generator SHALL contact only the allowed source for the selected site and omit the brief and other project data from the request.

#### Scenario: Download and adaptation
- **WHEN** The user selects one option
- **THEN** The project contains a separate Markdown copy, the chosen domain in its profile, and a DESIGN.md with guide tokens, the first scenario, component states, and a mobile layout

#### Scenario: Unusable response
- **WHEN** The source is unavailable or returns a redirect, an oversized document, HTML, or the wrong guide
- **THEN** The CLI reports the problem and neither creates the project nor substitutes another site

#### Scenario: Compatibility
- **WHEN** The user supplies an older profile or a local file without requesting a download
- **THEN** Create and plan still work offline and non-interactively
