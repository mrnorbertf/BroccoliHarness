# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# React tests

Choose tests based on observable behavior. Read `apps/web/package.json`, nearby tests, and `e2e/`. The starter uses Vitest for pure logic and Playwright for browser interaction.

| Scenario | Observe |
| --- | --- |
| Valid response | The user sees their product's result |
| Wrong type, foreign product, or missing field | Validation rejects the data and the success state stays hidden |
| Network failure and retry | Error appears, action is available again, retry changes the result |
| Slow request | Pending feedback appears and repeat input has no duplicate effect |

If Testing Library is installed, use actual providers, query by role and name, and await visible changes. Stub at the network boundary with the existing tools. Avoid assertions on private state, render counts, and whole-page snapshots.

Run `pnpm --filter web check` and relevant Playwright tests. Report stubbed and real requests. Reuse project tooling before introducing Jest, MSW, or a DOM environment.


License and attribution are retained in the [source notice](../../licenses/affaan-m.md).

[Original entry](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/react-testing/SKILL.md)

Resolve relocated resources through manifest.json links, keyed by source file and original target. Local paths start at this package root. Remote links are optional references.
