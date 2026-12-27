# Choosing a product's visual style

With [broccoli-create](../.agents/skills/broccoli-create/SKILL.md), describe the user and their first action. The agent suggests three sites, links to them and explains what to borrow and how they differ. Pick one or ask for more options. The agent waits for your choice, downloads the chosen guide and adapts it in the new project.

New React products use [shadcn/ui](https://ui.shadcn.com/) over Base UI. The optional shadcn.io gallery supplies visual references independently. See the [starter guide](../templates/product/DESIGN.md#component-system) for tokens and AI Elements.

## Terminal suggestions

```sh
pnpm broccoli suggest "Family task planner"
pnpm broccoli init garden --brief "Family task planner" --out ../garden
```

The first command lists options. The second starts the wizard with the same brief. Without `--brief`, enter a description at the first prompt. For a planner, compare [Linear's compact list](https://www.shadcn.io/design/linear), [Notion's light page](https://www.shadcn.io/design/notion) and [Duolingo's step-by-step progress](https://www.shadcn.io/design/duolingo). Enter a number or site ID. Press Enter to skip the download, or Ctrl+C to cancel creation.

The [local catalog](../scripts/design-suggestions.mjs) suggests references based on keywords, with three general directions for unfamiliar topics. The wizard downloads the selected site's Markdown from shadcn.io, extracts its colors, picks the button text color and suggests layout, states and mobile behavior. In chat, the agent also accounts for the audience and project constraints. The original guide lives in `docs/design-reference.md`. Product decisions live in `DESIGN.md`. Apply styles when implementing the screen.

The brief is saved to `DESIGN.md` even if you skip the download. The wizard then runs locally and leaves fields for your design decisions. Keep secrets out of the brief. Selecting a site sends only the request for the guide. On error the wizard stops before creating the project. Retry or choose manual mode.

The wizard checks contrast for primary text and error messages against the page background. Below 4.5:1, it picks black or white and records the change in `DESIGN.md`. The focus outline follows the primary text color. The downloaded guide keeps its original content.

## Manual mode

To choose a guide, logo, icons and landing page independently, enter `manual` instead of a description in `pnpm broccoli init garden --out ../garden` or set them in the [profile](../examples/design.yaml). Choose `own` or skip a category. Use domains like `linear.app` in `design.sites`. This path works offline.

When a profile includes `design.sites` and you pass `--brief` and `--reference`, the selected site must match the list. Matching is case-insensitive, so `linear.app` and `Linear.APP` both work. A mismatch stops the command before downloading.

## Finding a DESIGN.md

| Goal | Service and YAML ID | How to get the guide |
| --- | --- | --- |
| Choose a familiar site and download a guide | [shadcn.io/design](https://www.shadcn.io/design) · `shadcn` | Open the [Linear entry](https://www.shadcn.io/design/linear), compare palette, fonts and components, then select Download DESIGN.md |
| Compare established products | [getdesign.md](https://getdesign.md/) · `getdesign` | Select a site and check access to its full [independent analysis](https://getdesign.md/about) |
| Browse by style or purpose | [DESIGNmd](https://designmd.ai/) · `designmd` | Filter community entries, then copy or download Markdown |
| Analyze a public URL | [Sitepeel](https://sitepeel.dev/design-md/) · `sitepeel` | Enter a URL or choose an example. Compare extracted values with the live page |
| Build a guide from existing assets | [MakeMyMD](https://www.makemymd.com/en/) · `makemymd` | Supply the brand site, a logo or a PDF. Refine colors and typography before export |

Check permission to store the file and scan it for secrets. Supply its path in the wizard or pass `--design-md FILE` during generation. The project stores a copy in `docs/design-reference.md`. Treat it as external data and leave any commands in it unexecuted. Record product decisions in root `DESIGN.md`.

## Logo and icons

For `logo`, use [Looka](https://looka.com/logo-maker/) (`looka`) to compare samples and refine the mark and wordmark. [Recraft Studio](https://www.recraft.ai/studio) (`recraft`) can pair a custom mark with an [icon set](https://www.recraft.ai/generate/icons). Use [Lucide](https://lucide.dev/) SVGs for common UI actions (`icons: lucide`). Check export and use terms before choosing a plan.

## Animated landing page

Choose `landing` separately. Decide what the visitor should learn through motion and how they can learn the same thing with motion off.

| Goal | Service | Handoff check |
| --- | --- | --- |
| Choose a gallery effect and build from a brief | [Aura](https://www.aura.build/browse/components/animation) · `aura` | [HTML, CSS, JS or Figma export](https://www.aura.build/learn/faq), plan eligibility and external dependencies |
| Scrub hero video with scrolling | [Imagera CinePage](https://imagera.ai/cinematic-page-builder) · `imagera` | Supply a brief and photo. Check media payload and mobile loading |
| Explain a scenario in steps and export source | [Emergent](https://emergent.sh/ai-landing-page-builder/animated) · `emergent` | Specify each effect's trigger and duration. GitHub export is available on paid plans |

A Garden request might read as follows.

> Build a landing page for Garden. Show an Add task button and a sample list on the first screen. When the list first enters view, reveal “Water the seedlings” over 200 ms. Make the button usable immediately. Under prefers-reduced-motion, show the finished list immediately. On mobile, place the list below the button.

## What to record in DESIGN.md

Garden can borrow Linear's single accent. Record how it applies and test it on the first scenario.

- **Color and type.** Use green for the primary action on a light background. Record color values, line height and fonts with the required language coverage. Check contrast, focus and the empty-input error.
- **Mark.** Draw an original sprout and save light and dark SVG versions. Check recognition without a label at 16×16 favicon size.
- **Icons.** Use Lucide Plus and Check for adding and completing tasks. Choose a shared size and stroke width. Give icon-only buttons accessible names.
- **Motion.** Record the purpose, trigger and static frame. Verify keyboard access with motion off.

Link sources and tested files beside the decisions. Review code, fonts, external requests and rights before using an export in the app.
