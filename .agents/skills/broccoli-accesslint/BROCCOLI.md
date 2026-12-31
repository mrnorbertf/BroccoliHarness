# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# AccessLint

For each control inspect the accessible role, name and current state. Navigate without a pointer using Tab and Shift+Tab, activate with Enter or Space, dismiss a dialog with Escape and check focus restoration. Exercise invalid input and retry. Check the live region before and after the error. Inspect reflow at zoom, target spacing, obscured focus, contrast and reduced motion.

Record `accessibilityAudit` with the control, observed name or state, test method and any untested capability. Grade findings by impact and separate reproduced defects from questions requiring a human. Block failed requirements. A DOM snapshot cannot establish a screen reader announcement. Use local browser tools within the existing permissions. Do not send page contents to a service.


License and attribution are retained in the [source notice](../../licenses/accesslint.md).

[Original entry](https://github.com/AccessLint/skills/blob/d21ef5851de3a36f537aafc0582cdd2092a341a0/plugins/accesslint/skills/accessibility-inspect/SKILL.md)

Resolve relocated resources through manifest.json links, keyed by source file and original target. Local paths start at this package root. Remote links are optional references.
