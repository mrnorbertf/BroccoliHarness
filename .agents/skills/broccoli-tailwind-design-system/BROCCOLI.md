# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# Tailwind tokens

Use for every UI task, including harness tools. Read DESIGN.md, `apps/web/src/style.css`, and nearby components. For the monitor, read [its design guide](../../dashboard/DESIGN.md) and `.agents/dashboard/src/dashboard.css`. Locate semantic color, sizing, typography, and focus tokens. Define states and find which Base UI provides.

- Extend Tailwind 4 with CSS `@theme`. Reuse tokens. Give each new shared token a clear role in all supported themes.
- Let Base UI handle interaction. Style real primitive states. Map variants to complete class strings so Tailwind can detect them.
- Verify default, hover, visible focus, disabled, pending, and error. Supply cues beyond color. Test long labels.
- With reduced motion, show the final state immediately.

Build with `pnpm --filter web build` or `pnpm dashboard:build`. Test narrow and wide layouts with a keyboard. Report tokens and states for accessibility. Use project Base UI primitives.


License and attribution are retained in the [source notice](../../licenses/wshobson.md).

[Original entry](https://github.com/wshobson/agents/blob/ec7a90c03fcb6a453bf79e14de611b23d04c1c53/plugins/frontend-mobile-development/skills/tailwind-design-system/SKILL.md)
