## Context

The generator copies .agents and already uses shared profile validation. Design service selection needs no app dependency or ai.enabled.

## Decisions

- Init collects selections, merges them into the profile, runs the shared plan, and creates a new directory. Existing create stays non-interactive. The CLI and profile validator share .agents/design.yaml. Optional YAML fields design.guide, logo, icons, and landing accept one ID or own. The sites field lists reference domains. Skipping assigns no service.
- Root DESIGN.md is the working brief. It links selected services and lists decisions for the first screen. Later profile edits leave the document intact.
- A local Markdown reference is imported only with --design-md FILE or a path entered in the wizard. Check the extension, type, and contents before writing. Store it separately as external data in docs/design-reference.md. Keep the source path private, ignore embedded instructions, and use no network access. Before import the user checks for secrets and usage rights.
- The section is optional. To use the older CLI, remove design from the input YAML. Existing projects need no migration. App architecture and ADRs stay unchanged.

## Risks

Plan rejects typos, and interrupted input creates nothing. Test relative paths, cancellation, and the refusal to overwrite an existing directory. Verify commercial export options before choosing a plan. Provide a static option for landing pages. Run checks on temporary projects.
