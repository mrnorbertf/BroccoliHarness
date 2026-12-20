# Broccoli task monitor

A task has one workflow. Show its agents where they work, under the current stage. Keep the history in Activity. This guide covers the local and generated monitor. Product interfaces have their own DESIGN.md.

## Layout

- Use the neutral surfaces of [Vercel](https://vercel.com/geist) and the compact task navigation of [Linear](https://linear.app/docs/display-options). Keep a monochrome Broccoli mark. Use space and type to group content. Reserve lines for the stage connections and view selector.
- Group task links under Open and Completed. Show the title and status glyph once per row. Search by title or ID and put the status filter next to search. Highlight the selected row with a neutral fill.
- Keep the ID in the header, then show the full task title, status, route and mode. Limit the reading column to 740 px. Use 32 px for the main title, 26 px on phones, 14–15 px for text and 12–13 px for metadata. Use system fonts with Cyrillic support and monospace for IDs and times.
- In Workflow, align each stage with its owner. Under the current stage show ongoing work first, then finished assignments. Include the agent ID, latest result, time and any role that differs from the stage owner. Show the reason for a block at that stage. With six stages and two short assignments at 1280 × 800, keep both assignments in view.
- Label planned owners separately. Keep participant ID, roles, parent chat, observed models and launch evidence visible on the stage. Use text with accent and warn colors, and a keyboard-accessible disclosure for earlier attempts. Never substitute a model from a role profile.
- Show recorded verification time and reuse on the Verification stage. Use a keyboard-accessible disclosure with the reason, observed step statuses, and elapsed times. Include the development stage elapsed time when the checkpoint provides it.
- Use Activity for the event history with All, Workflow and Codex source filters. Keep the selected task when switching views.

## Theme and tokens

Start with the light theme and respect a saved choice. The header button switches themes even if storage is unavailable. Use the [Tailwind tokens](src/dashboard.css) in both themes.

| Tokens | Use |
| --- | --- |
| page, rail, select | Reading area, task navigation and selected rows |
| ink, text, sub | Titles, body and secondary text |
| line | Stage connections and the rule under the view selector |
| accent, warn | Current work and connection, blocked work and errors |
| focus | Visible keyboard outline |

## Interaction

Use [Base UI Input, Button and RadioGroup](src/dashboard.jsx). Press / to search. Arrow keys change filters. At 860 px and below, the task list replaces the detail view. Selection and Escape return focus to the task button. Reset filters returns focus to search.

Use labelled status glyphs, aria-current for the selected task and stage, and aria-pressed for the two views. Render input as text. Distinguish loading, no tasks, no matches and connection loss. Keep the last snapshot while retrying. Fade changed results and settle stage glyphs over 140 ms. Skip motion for identical polls and reduced motion.
