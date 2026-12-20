## Approach

Use the reviewed monitor-layout-study layout with existing Base UI controls and Tailwind tokens. Derive the stage list and chronological activity from the same snapshot. Show each assignment only under the current stage. Keep status filters behind a labelled button. Expose the selected task in the URL and put focus back on the task picker on phones.

## Risks and recovery

Exercise hidden controls, no matches, a blocked task, disconnection and keyboard navigation in both themes. Reverting the monitor and browser assertions restores the previous presentation without a migration.
