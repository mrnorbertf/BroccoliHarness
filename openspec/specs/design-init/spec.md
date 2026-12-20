# design-init Specification

## Purpose
Preserve the user's visual design choices in a standalone project.

## Requirements

### Requirement: Choice before generation
The generator SHALL show linked options for a guide, logo, icons, and AI landing page during init, with custom selections and a skip option.

#### Scenario: Independent sources
- **WHEN** The user picks a site guide and domain and independently selects icons and a landing page
- **THEN** The new project saves the selection in broccoli.yaml and the links in DESIGN.md without network requests or enabling AI modules

#### Scenario: Skip and compatibility
- **WHEN** The user skips every item or runs the existing create command without design options
- **THEN** The profile and plan omit design and create runs non-interactively

#### Scenario: Error or interruption
- **WHEN** Init is interrupted before completion or the YAML has an unknown option
- **THEN** The target directory is not created and the CLI reports an error

### Requirement: Design handoff
The planner SHALL validate the selected categories consistently in the harness and product. The generator SHALL keep external references separate from team decisions.

#### Scenario: Existing guide
- **WHEN** The user explicitly passes a local Markdown file during generation
- **THEN** The project includes a separate reference copy and a brief with adaptation tasks. The profile omits the local source path

#### Scenario: Guide unavailable
- **WHEN** The user specifies a missing or invalid file
- **THEN** The command fails before writing the project
