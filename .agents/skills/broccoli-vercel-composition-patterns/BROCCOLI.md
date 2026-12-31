# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# React composition

List two real uses. Look for flags that allow incompatible states. Explicit props suffice for a single simple component.

1. Separate behavior, shared markup, and content. Split variants with different actions into named compositions. Use children or explicit slots.
2. Lift state to the nearest common owner. For related parts in a deep tree, a provider can expose state, actions, and metadata. Keep server cache in its owner.
3. Preserve controlled and uncontrolled contracts. Verify Base UI forwards refs, handlers, accessible name, and disabled state to the final element. Avoid nested buttons.
4. Support both public APIs during migration. Check all TypeScript callers.

Show a small before-and-after example. Test keyboard use, exactly one handler call, and focus restoration. Run `pnpm --filter web check`.


License and attribution are retained in the [source notice](../../licenses/vercel-labs.md).

[Original entry](https://github.com/vercel-labs/agent-skills/blob/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/composition-patterns/SKILL.md)
