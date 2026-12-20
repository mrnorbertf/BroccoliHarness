## Context

Chat and Workspace need the same planning decision while retaining their own execution and approval boundaries.

## Decisions

Separate read-only plan selection from workflow state updates. Keep explicit choices and project-specific route definitions. Treat acceptance gates as constraints across replans and keep accepted evidence where inputs remain valid. Attribute new task risk independently from pre-existing workspace changes. Limit Workspace delegation to capabilities available in its client.
