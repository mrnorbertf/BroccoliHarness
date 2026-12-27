# agent-browser Specification

## Purpose
Isolate browser checks from the user's personal session and other tasks.

## Requirements

### Requirement: Browser selection
Agents SHALL use isolated headless Chromium by default in the harness and generated projects.

#### Scenario: Parallel checks
- **WHEN** Two agents check the same address
- **THEN** Each works in a fresh headless context with separate cookies and localStorage

#### Scenario: Demonstration
- **WHEN** The user asks to see the check
- **THEN** The agent opens a separate Chromium window with its own context

#### Scenario: Personal browser
- **WHEN** The user explicitly requests their own Chrome for the task
- **THEN** The agent uses only the specified tabs for that task and returns to headless mode afterward

#### Scenario: Isolated browser unavailable
- **WHEN** Isolated Chromium is unavailable and the agent has no permission to use the user's Chrome
- **THEN** The agent reports the limitation without connecting to those windows or importing the profile

#### Scenario: Persistent test sign-in
- **WHEN** An approved test account needs to stay signed in between runs
- **THEN** The agent uses a profile outside the repository, dedicated to that project and agent. Its state stays out of CI and other agents' sessions
