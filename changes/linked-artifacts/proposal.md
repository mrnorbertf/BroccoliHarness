# Linked change documents

## Goal

As a maintainer, I want one place to update intent and acceptance criteria, one technical plan and a visual plan only for interface work.

## Why

Keeping scenarios, task lists, archived deltas and current requirements synchronized creates conflicting instructions. A worker can act on the wrong version even when all files exist.

## Approach

Keep decisions at stable paths. Freeze accepted documents and use Graphify to verify explicit references locally. Keep test outcomes in the workflow report. See the [design](design.md).

### Scenario: Connect the visual plan

For a UI task the visual plan links to both intent and technical design. After verification the graph connects the matching scenario to its evidence and revision.

### Scenario: Reject broken traceability

A missing link, stale decision or unavailable graph builder must prevent acceptance.
