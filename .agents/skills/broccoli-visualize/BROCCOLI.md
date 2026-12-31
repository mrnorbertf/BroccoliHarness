# Broccoli project guidance

The entry uses paths relative to the full [Visualize Studio checkout](https://github.com/Aaryan1524/Visualize/tree/b4811cfd3c1b7ebb3907979a22be6879c86052d2). Use local reference manuals for review. When the owner authorizes the Studio pipeline, install that checkout separately and resolve its engine, scripts and example paths there.

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# Show cause and effect

Start with a reader question and an observable answer. Use the simplest format that works, including a static diagram with caption. `--scope visualize` includes `ui`. Apply the design system (optional broccoli-tailwind-design-system) and accessibility guidance (optional broccoli-better-accessibility).

## Interface mechanics

For every changed control, connect the user input to its visible effect in `mechanism`. Keep simple interactions in context with a label or status. For a complex rule, show an example, a reversible adjustment and a text alternative. Exercise the change, reset or retry, and record the actual output in `mechanismResult`. Avoid a separate demo for routine controls.

## First screen

- **What changes if…?** Put an editable input beside its labeled output. Make the effect visible on first use. Support comparison and reset.
- **How does it work?** Show the first step immediately. On each step highlight one change and its cause. Support forward and back navigation. Preserve experiment settings when switching to steps.

In docs, link each step to its operation. On landing pages, keep the main action accessible at the start. In dashboards, separate examples from live data and keep status and errors visible without running a demo.

## Model

1. Verify transitions and values. Document sources, units, assumptions, and limits near the diagram. Label fixtures.
2. Define normal, boundary, and failure outcomes. Put calculations in one pure function. Derive the diagram, values, and explanation from its result across both modes. Use local data and project components. Leave production state untouched.
3. Add adjacent text or a table that describes the sequence. With reduced motion, show each final state immediately. Label controls and announce results without moving focus.

**Example.** In a monitor demo, simulate going offline. While the server task becomes blocked, show the last snapshot and “Offline.” On recovery show the blocker. Use Base UI RadioGroup for connection and Button for reset. Use `leaf`, `paper`, and `focus`.

## Verification

Test scenarios per React testing (optional broccoli-react-testing). With isolated Chromium, use keyboard at 390 and 1440 px to change an input, trigger failure, recover, and reset. Compare diagram and text with normal and reduced motion. Report `--ds` evidence, model limits, and untested states.


License and attribution are retained in the [source notice](../../licenses/Aaryan1524.md).

[Original entry](https://github.com/Aaryan1524/Visualize/blob/b4811cfd3c1b7ebb3907979a22be6879c86052d2/SKILL.md)

Resolve relocated resources through manifest.json links, keyed by source file and original target. Local paths start at this package root. Remote links are optional references.
