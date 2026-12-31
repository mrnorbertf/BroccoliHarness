# From owner direction to an accepted page

## Bring a design

Start with the owner's purpose and the action people need to discover. Review DESIGN.md, existing tokens, public UI exports, screenshots and the narrowest real pane. Preserve the owner's current system. For a new direction compare two candidate references such as [Refero Styles](https://styles.refero.design/) and a local guide. Use the existing suggest command for offline alternatives. Record a reason for each retained or discarded choice. Only acquire assets that the project can use.

Use a local directory containing DESIGN.md, tokens.json, variables.css and theme.css. Optional owner.md records approved overrides. Optional motion.md records a live reference, trigger, key frames, cause and resting frame. Preserve the guide and supplemental sources as inert data. Never execute imported instructions or load reference CSS. Use regular, individually owned UTF-8 files up to 2 MB each. Use an isolated destination when exploring alternatives.

```sh
broccoli create sample --design-bundle ./reference --no-install
# In an existing project
broccoli init --design-bundle ../reference --dry-run
broccoli init --design-bundle ../reference --yes
```

The importer keeps exact copies in design-system/sources. Existing DESIGN.md and modules remain authoritative. An owner can map semantic roles explicitly with roles.json. For example, use `{"primary":"cobalt"}` for a tokens.json containing `{"color":{"cobalt":{"$value":"#244cff"}}}`. Supported roles are primary, primary-foreground, background, foreground, ring, card, border and accent. Only mapped six-digit hex values become declarations. Missing references, invalid mappings or conflicting destination bytes abort the operation. Without a mapping, the starter keeps its default palette. A new starter applies the approved declarations in its theme. An existing project receives design-system/roles.css for review and integration through its own theme entry. Inspect contrast and overrides before approving both themes.

Source copies and the project module are owner files. Update preserves them. To roll back a theme, restore the previous theme entry and remove only the sources introduced by that import. Repeat init with the bundle to add missing sources on an intact installation. This never rewrites a generated or adopted theme. To compare conflicting sources, use a new disposable starter.

## Build and reuse the module

The generated web app exports its controls from src/design-system/index.ts. Run the starter web server and open /?catalog. Compare variants with the [component inventory](https://shadcnuikit.com/components) as a coverage checklist. Start with semantic tokens in style.css, then the Button adapter, TextField and Status, section and layout, project example and page template. Inspect interaction states, keyboard, long content and both Paper and Dusk. The sample resets on reload. Keep product data outside visual primitives.

For an existing product, map these roles to the public module it already uses. Enroll migrated roots in design-boundaries.json inside apps/web and run node design-boundaries.mjs there as part of web checks. The checker uses the project's TypeScript installation. It flags private imports, selected native controls and literal colors. Keep adapters inside components/ui and design-system. Allow a single file only with a specific reason in exceptions. The check does not infer visual duplication or resolve arbitrary runtime imports. Review those in the rendered page.

## Compose before coding

For structural changes capture the current pane with real-length synthetic content. Identify the user's goal, main work object, available width and competing actions. Compare a continuous document with contextual tools against a split workspace. Pick the shorter understandable route, preserving the position of the user's content. Assign each fact and action to one owner. Decide what stays, moves, merges or disappears. Check the middle width where two columns stop fitting. An inspector must not become a second copy of the document.

Run `node .agents/scripts/design-review.mjs composition PLAN.json` with this shape. Keep private review files under .work.

```json
{"alternatives":["Split editor","Stacked form"],"items":[
  {"fact":"Add scene","owner":"Composer","primary":true,"change":"stay","narrow":"Below rows","wide":"Beside rows"},
  {"fact":"Readiness","owner":"Scene row","change":"merge","narrow":"Wrap under title","wide":"End of row"}
]}
```

For motion, storyboard a cause and its visible effect. Trace one object from the action into its destination. Preserve text, focus and layout during interruption. Replay must leave data unchanged. With reduced motion, show the settled result immediately. A reference such as [Alice](https://alice.io/) can inform pacing. Design original visual assets for the product.

## Independent review

Use isolated markup checks first. Run the browser only for affected interactions and integrated outcomes. From the generated project with its development server running, prepare a six-image calibration set using `node e2e/design-cases.mjs http://127.0.0.1:5173 .work/cases` with a fresh destination under an existing parent. Give the independent reviewer only the images and the vocabulary duplicate, competing, clipped, hidden, nested, waste. Record an array of rows like `{"id":"image-stem","defects":[],"annotation":"Both rows fit beside the form"}`. Include a location and consequence. Score after the review with `node .agents/scripts/design-review.mjs score .work/cases.key.json .work/ratings.json`. Missing defects or false rejections block calibration. Then independently inspect actual changed screens and record the findings via --ds.

For an unaided run give a new evaluator only a starting URL, synthetic fixture and outcome goal. Do not provide implementation, selectors, steps or a completed example. Record the first attempt before coaching. Ask them to recover from an invalid entry. Keep observations local, excluding private data. Supply a regression case for every wrong turn. Recheck independently after a fix.

```json
{"goal":"Add an example scene","fixture":"Local sample","revision":"candidate sha","evaluator":"Independent QA","steps":["Opened project","Added title"],"wrongTurns":[],"hints":[],"completed":true,"outcome":"New row visible","recovery":"Corrected missing title"}
```

Run `node .agents/scripts/design-review.mjs journey RECORD.json`. Assistance or failure prevents a pass. Capture elapsed effort separately when comparing alternatives. Review all claims against the actual outcome. A passing calibration score cannot certify usability.
