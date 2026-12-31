# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# UI accessibility

Choose one end-to-end path with failure and retry. Define focus order, action names, and outcome announcements up front. Verify without a mouse.

- **Keyboard.** Check Tab, Shift+Tab, Enter or Space for buttons, Escape for dialogs, and arrow keys for composite widgets. Keep focus visible and unobscured, then return it to a logical place.
- **Semantics.** Prefer native HTML and Base UI behavior. Check accessible names, roles, states, and field-error associations. Give fields labels. Mark unavailable actions and prevent activation.
- **Feedback.** Update an existing live region. Identify errors without color. Preserve managed focus through pending and retry states. Avoid duplicate announcements.
- **Perception.** Test zoom, narrow screens, long labels, hit targets, and reduced motion. Walk the path with a screen reader when available.

Report the step, expected and actual behavior, environment, and reproduction. Distinguish Playwright, accessibility tree, and screen reader results. A single automated test cannot establish WCAG conformance.


License and attribution are retained in the [source notice](../../licenses/jakubkrehel.md).

[Original entry](https://github.com/jakubkrehel/skills/blob/2c72762dbc0c87b787ee4ec3e8c9de2579e57c5a/skills/better-accessibility/SKILL.md)
