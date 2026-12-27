# Single command installation

## Goal

Let a developer run a packaged CLI in an existing repository or create a new application from an empty parent directory.

## Why

Cloning the development repository and manually copying a stack-specific template puts existing work at risk.

## Approach

Ship an allowlisted distribution with a local runtime, agent choices and the built monitor. Discover existing checks. Protect user files on updates and removal. Keep external publication separate.

### Scenario: Manage an existing project

A caller in a separate repository installs, diagnoses, updates and removes the workflow while retaining project files, local guidance and checks. A conflicting edit prevents replacement.
