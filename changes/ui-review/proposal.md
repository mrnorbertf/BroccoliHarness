# UI review

## Goal

Require the person or agent accepting an interface to see the rendered result and exercise the changed behavior.

## Why

A passing suite and a generic design note can hide clipped controls and actions that complete without updating the user's data.

## Approach

Enforce separate design and browser observations through the shared workflow gate. Keep screenshots local. Apply the same gate to Workspace and stage cards. On integration or candidate changes repeat the review in the selected checkout. Preserve non-UI behavior.

### Scenario: Reject superficial UI evidence

A generic note, missing screenshot or missing interaction outcome prevents verification even with a manual exception.

### Scenario: Accept reviewed UI

A reviewer inspects narrow and wide screenshots, exercises the actual flow and recovery and records outcomes alongside successful checks.
