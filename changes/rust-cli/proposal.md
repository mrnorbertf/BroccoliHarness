# Migrate the Broccoli CLI to Rust

## Goal

Developers and agents can run the full CLI natively, including workflow, roadmap, planning, artifacts, the generator and installer. Existing projects and script consumers keep working.

## Why

Measurements on local project data show substantial startup overhead on frequent reads. Changes must preserve verification, integration and upgrade behavior.

## Approach

Port command groups behind shared state and file contracts. Compare arguments, output, exit codes, timing and file effects with the existing scripts before switching defaults.

### Scenario: Read and validate the same project

Compare status, roadmap check and next, planner JSON and artifact graphs against the same inputs. Reject missing dependencies, stale acceptance and invalid links.

### Scenario: Resume a workflow after a lost response

Reject invalid writes before commit. Preserve locks and replay a committed trusted event without duplicating history or roadmap changes. Existing clients can continue the task.

### Scenario: Install and upgrade from the distributed CLI

Create a standalone project and install in an existing project. Preserve custom files and checkpoints on update. Retain user additions on uninstall.
