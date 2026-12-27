## Decisions

- Vite builds React and Tailwind 4 for the standalone local monitor. Use the web theme's leaf and paper colors and Base UI primitives. Preserve the three public resources and HTTP access policy.
- Focus follows search, the status group, task links, and the source group. Arrow keys change the selection. Empty results offer a reset. Connection errors retain the last snapshot. The status region announces connection changes. Cards, progress, and new events animate on change. Reduced motion shows the final state immediately.
- The lead includes ui in scope and records design decisions and verification. Compare known UI files with their initial state to catch missing scopes. Preserve compatibility with existing checkpoints and tasks without interface changes.
