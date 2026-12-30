# Review the running interface

For every changed surface, read all routed skills in full. Design, accessibility, visual inspection and functional checks remain mandatory with no installed skills. Compare the affected paths and user stories with the approved surface list in the UX plan. Give each distinct journey a separate ID. Cover shared components in the layouts they affect. Return to design when scope changes.

## Stage routing

At discovery and requirements, compare user paths and cost of errors. At design and implementation apply the full selected skills. Each surface needs distinct, concrete observations (12 or more characters for each field below).

| Method | Design or findings | Verification |
| --- | --- | --- |
| Frontend Design | `direction` for hierarchy and identity | Readability and grid at both widths |
| UI UX Pro Max | `rationale` for density and tokens | Check contrast and spacing |
| Bencium | `journey` through failure and recovery | Actual outcome and retry |
| Visualize | `mechanism` connecting a control to its effect | `mechanismResult` after operating the control |
| Web Design Guidelines | Component and interaction states | `webAudit` for a concrete browser behavior |
| AccessLint | Accessible name, state and keyboard operation | `accessibilityAudit` with control, method and observed result |

The local capture includes the first line of the focused control's accessibility snapshot. Use synthetic data. Review this alongside keyboard behavior and screenshots. Record limits of assistive technology coverage. In-flight designs missing new decisions must return to design.

React Native and Expo use `native` scope, which implies UI. Mark the native surface with `platform: "native"` and supply a concrete `nativePlan` for device testing. Check gestures, list performance, text scaling and navigation with the native skill. This browser runner cannot certify native builds. Keep native delivery blocked until a device evidence adapter is available.

## Design

Use one `--ds` JSON object with a `surfaces` array at design or research findings. Each entry describes a user action, tokens, component and accessibility decisions. Order states from initial through failure and recovery to success. Add relevant intermediate states such as pending and disabled. Use `persistence: true` to check the resulting value again after reload. For a transient outcome, explain why storage does not apply instead.

```json
{"surfaces":[{"id":"tasks","direction":"One aligned column of task titles","rationale":"Dense rows expose more saved tasks","journey":"Retry keeps the title in the field","mechanism":"Saving adds the title to the list","guide":"DESIGN.md list hierarchy","tokens":"leaf text on paper","component":"Save button and status region","accessibility":"Keep the focus ring on Save during retry","states":["initial","failure","success"],"persistence":true}]}
```

## Exercise the integrated candidate

Run the application locally with synthetic data. Never use a paid or external action without authorization. The capture helper allows loopback HTTP requests. Check the app's own upstream configuration and use an isolated test account. The reviewer must know which operations are simulated. A local fixture cannot prove a production integration.

Prepare a JSON recipe in the task tree with the same IDs and states. Use a CSS selector for a specific visible outcome, and expect its exact trimmed inner text. Use a meaningful result such as a saved title. Button visibility alone cannot establish the effect. Each step performs one action. Available actions include keyboard `press`, CSS `click`, `selector` with `fill`, a one-request `abort` glob and `reload: true`. The helper checks keyboard focus and horizontal overflow. Reopening repeats the success assertion. For applications where reloading alone cannot reopen the saved item, exercise that additional path and record the result explicitly.

```json
{
  "tasks": {
    "path": "/tasks",
    "initial": {"selector": "#status", "text": "Ready"},
    "failure": {
      "steps": [{"press":"Tab"},{"selector":"#title","fill":"Morning"},{"press":"Tab"},{"abort":"**/api/tasks"},{"press":"Enter"}],
      "selector": "#status", "text": "Save failed. Retry."
    },
    "success": {
      "steps": [{"press":"Enter"}],
      "selector": "#tasks li:last-child", "text": "Morning"
    }
  }
}
```

After the implementation pass, run the following command from the active task tree with the project's installed Playwright and Chromium. For a read-only reviewer the lead prepares the evidence before dispatch.

```sh
node .agents/scripts/ui-capture.mjs add-task http://127.0.0.1:5173 .work/recipe.json
```

A single headless Chromium process serves up to two isolated contexts at once, one at 390 px and one at 1280 px. The default is `BROCCOLI_UI_WORKERS=2`. On a memory-constrained machine use `BROCCOLI_UI_WORKERS=1 node .agents/scripts/ui-capture.mjs add-task http://127.0.0.1:5173 .work/recipe.json` to close the narrow context before opening the wide one. Other values fail before replacing captures. See [worker measurements](browser-worker-budget.md). This setting only affects this helper. It does not change the Playwright Test worker pool.

The starter's `pnpm --filter web check` includes browser-free React markup checks for the heading, action and initial status. Use these for early feedback. Keep both viewport captures, the overflow check and the keyboard failure and retry journey for acceptance.

Every successful assertion produces a PNG. A failed assertion invalidates the run. Review the browser output and fix the defect before recapturing. The helper saves a separate failure directory with reproduction steps and a screenshot when the page is available. Share that path with the implementer. Fresh runs replace the current passing captures. The helper is deliberately small. For a more complex journey extend the project test and supply the same ordered evidence with exact visible assertions and action records.

## Inspect the images

Open the files in `.work/ui-review/ID/`. For a frame named `tasks-success-wide.png`, an approved comparison image can be provided at `changes/ID/approved/tasks-success-wide.png`. Have a reviewer approve the reference before verification. A missing reference appears as `unbaselined`. Never promote a fresh image automatically.

The helper compares decoded pixels locally. View each `-overview.png` and every changed `-detail.png`. The latter contains the full-resolution changed region with surrounding context. Inspect the original at full resolution for text, contrast, grid, spacing, hierarchy, focus and control boundaries. The per-surface JSON lists actions, results and comparison regions. Open these files directly without launching Chromium again. Identical pixels alone never grant approval. A fresh journey is required for every verification. The helper does not automatically reuse earlier visual decisions.

Compare the reviewed state with the intended design. Trigger the actual journey and check keyboard interaction, errors, retry, success, reopening, reduced motion and side effects. Send reproduction steps, expected and actual results and the failing images to the implementer. Block on defects, absent screenshots, missing access or unsupported operations. After fixes rerun the entire affected journey on the updated candidate.

## Approve

Provide `workflow verify` with a `--ds` JSON object containing the reviewer, a passing verdict and one entry per approved surface. Replace every example value. Copy the digest printed for that surface into `reviewed` after inspecting all of its states. Preserve concrete findings for each viewport. The lead checks that all affected surfaces are included.

```json
{
  "reviewer": "QA agent 2",
  "verdict": "pass",
  "surfaces": [{
    "id": "tasks",
    "webAudit": "Save preserved input during retry in TaskForm",
    "accessibilityAudit": "Tab exposed the Save button by name in the focus snapshot",
    "mechanismResult": "Morning appeared once in the list after reload",
    "reviewed": "replace with the printed digest",
    "narrow": "At 390 px the error wraps above Save without obscuring it",
    "wide": "At 1280 px the title remains next to its status",
    "readability": "Long labels stay legible at zoom",
    "contrast": "Dark leaf text remains distinct on paper",
    "grid": "Title and save action share the form gutter",
    "focus": "Focus ring stays visible during retry",
    "action": "Enter Morning and press Save",
    "expected": "One item named Morning",
    "actual": "Exactly one Morning row remained after reload",
    "keyboard": "Tab reached Save and Enter submitted",
    "recovery": "Aborted first POST preserved the title and retry saved once",
    "motion": "Reduced motion skipped the transition"
  }]
}
```

The workflow checks the current revision, surface and state coverage, files, observations and digests. It archives the reviewed images and rechecks them before delivery. The local browser runner and reviewer remain trusted. The workflow cannot prove that a reviewer looked at every pixel or detect fabricated evidence from someone with write access to the project. Verify that the archive in the workflow report is intact before removing any local copies for worktree cleanup. Preserve unrelated files.

The CLI prints previous visual findings only when the latest successful review has the same revision and the full capture digest matches. That digest includes browser version, URL, surface design, steps, expected and actual state, baseline comparison and every image. Re-run the functional journey even for identical frames. Confirm the observations before submitting them. A successful outcome must be visible outside the triggering control.
