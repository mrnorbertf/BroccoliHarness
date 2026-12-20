# Broccoli task monitor

Show the current task, stage and agent activity first. On wide screens, keep the task list on the left. On narrow screens, expand the list in the page flow and keep the selected title in the main panel.

## Components

- Use the [Tailwind theme](src/dashboard.css). Use leaf for actions, paper for the background, surface for panels, ink and muted for text, rule for dividers and focus for keyboard focus. A blocked state pairs an icon and text with alert and alert-bg.
- Use the system font with Cyrillic support for user input. Use monospaced text or tabular figures for IDs, times and counters.
- The [React components](src/dashboard.jsx) use Base UI Input, Button and RadioGroup. Arrow keys change status and source. Long controls wrap onto two lines on small screens. Mark the active stage with aria-current. Render user input as text.
- Distinguish loading, no tasks, no matches and connection loss. Resetting filters returns focus to search. Keep the last snapshot when disconnected.

## Motion

When switching tasks or receiving an event, fade content in over 320 ms with a 7 px offset. Highlight a new stage for 380 ms and fill the progress bar over 400 ms. Pulse the connection indicator twice on connect. Identical polling results must not restart animations. Show final states immediately with reduced motion.
