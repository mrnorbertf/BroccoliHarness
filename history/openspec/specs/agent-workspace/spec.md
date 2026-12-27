# agent-workspace Specification

## Purpose

Give a project owner an optional local interface to queue roadmap goals, discuss work with an agent and accept verified changes while preserving the standalone project workflow and read-only monitor.

## Requirements

### Requirement: Optional execution
The companion SHALL require an authenticated owner session for a selected checkout and preserve the read-only monitor.

#### Scenario: No extension installed
- **WHEN** a developer generates a project
- **THEN** its normal CLI and visualization work independently

#### Scenario: Untrusted request
- **WHEN** a caller lacks the session capability or presents a different origin
- **THEN** no action or project read occurs

### Requirement: Queue and review
The service SHALL associate approved starts with a durable intent, enforce prerequisites and require current verification for delivery.

#### Scenario: Batch and restart
- **WHEN** a launch reply is lost or the service restarts
- **THEN** a repeated intent cannot dispatch a duplicate and ambiguous attempts require reconciliation

#### Scenario: Parallel candidates
- **WHEN** two independent writers run concurrently
- **THEN** their checkout edits are isolated and integration rejects conflicting edits

### Requirement: Agent conversation
The task SHALL retain its thread and distinguish discussion, blocking questions and explicit requirement changes.

#### Scenario: Discuss during execution
- **WHEN** a user addresses an active agent
- **THEN** the same card shows delivery status and the agent reply without changing the agreed brief

#### Scenario: Change a verified task
- **WHEN** the owner applies a new brief
- **THEN** the prior verification cannot authorize delivery and the current task requires new work and checks
