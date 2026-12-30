# Focused series

## Goal

Let the lead integrate related, individually accepted task worktrees after a single fresh full CI run on their combined commit.

## Why

Focused checks give fast feedback. Two passing changes can still break each other. Checking the combination before integration catches these failures while sharing the cost of full CI.

## Approach

Use `pnpm workflow series ID ID [ID...]` for distinct delivered tasks on the same base. Compose an isolated candidate containing every verified tip as an ancestor. Evaluate the standard full run for every member. Only fast-forward once to the tested revision after rechecking inputs. Keep single-task merge and batch unchanged. After a lost response inspect base ancestry and retry outstanding cleanup individually.

### Scenario: Share one full run

- Fixture: Two clean managed siblings that pass focused verification independently.
- Evidence: One full run covers both tasks. The base advances to the tested commit and both clean worktrees and branches retire.

### Scenario: Block a combined regression

- Fixture: Two individually passing siblings that fail a full check only when combined.
- Evidence: Integration fails, the base stays unchanged and both branches and worktrees remain available.

### Scenario: Reject stale members

- Fixture: A branch tip moves after acceptance.
- Evidence: Reject before CI or base movement and preserve both worktrees. Recheck inputs after CI as well.
