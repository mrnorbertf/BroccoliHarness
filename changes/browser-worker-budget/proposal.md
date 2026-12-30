# Bound browser work

## Goal

Give a developer a low-memory capture option and fast feedback on starter markup while retaining browser acceptance.

## Why

Two simultaneous pages increase resident memory. Markup alone misses keyboard and recovery failures.

## Approach

Keep one shared browser per capture with either one or two independent contexts at a time. Preserve both widths and all mandatory assertions. Render the initial starter component in the existing web checks before browser acceptance.

### Scenario: Bound concurrent views

- Fixture: Two viewport jobs for one surface under default, serial and parallel settings.
- Evidence: Peak active jobs match the limit, each width runs once and both complete before returning.

### Scenario: Reject unsafe runs

- Fixture: An invalid worker setting or a failed width with another job outstanding.
- Evidence: Reject invalid settings before work. Propagate failure after active work settles. Never approve partial evidence.
