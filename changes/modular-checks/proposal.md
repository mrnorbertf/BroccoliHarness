# Run checks by module

## Goal

A developer can run unit, contract or browser checks for one product module without building unrelated modules.

## Why

The current web, Rust and browser groups select whole layers. A small module edit can therefore require unrelated setup.

## Approach

Let projects identify self-contained package scripts in the existing full inventory. Run an explicit subset for development and keep full verification mandatory for integration.

### Scenario: Skip unrelated builds

- Fixture: Two modules with unit, contract and browser scripts and an unrelated build.
- Evidence: Each selected kind invokes only the requested script. An unknown selection fails before dispatch.

### Scenario: Isolate module fixtures

- Fixture: Scripts write the same fixture name. One script fails and is retried.
- Evidence: Every step starts with its own empty writable directory. Success and failure both clean it up.

### Scenario: Cover the combined inventory

- Fixture: Two modules in the full CI profile and a version omitting one declared script.
- Evidence: The combined module run covers all declared scripts exactly once. A missing entry fails before dispatch. Full CI retains unrelated gates.
