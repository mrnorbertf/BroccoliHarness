# __PRODUCT__ Visual Style

Use the first scenario in the [project profile](docs/project-profile.md) to make the decisions below before designing the screen. For each reference, record what serves the user and what you will adapt.

## Component system

Use [shadcn/ui](https://ui.shadcn.com/) with Base UI and Tailwind 4. Check [local components](apps/web/src/components/ui) first. Run `pnpm dlx shadcn@latest add dialog` from `apps/web` when a dialog is needed. Review the diff and preserve local variants. The [configuration](apps/web/components.json) uses base-nova and the @/ alias for src.

Map brand choices to semantic roles in [style.css](apps/web/src/style.css). Paper supplies the background and leaf supplies primary and ring. Keep visible focus and test foreground contrast across states.

For AI interfaces, start with [AI Elements](https://ui.shadcn.com/docs/ai-elements). Add only the components the scenario needs. Test streaming, cancellation, failure and retry with keyboard access and concise status announcements. The official [shadcn skill](https://ui.shadcn.com/docs/skills) is an optional installation for coding agents.

## Sources selected at setup

__DESIGN_SOURCES__

The selection lives in [broccoli.yaml](broccoli.yaml). The generator does not connect services or fetch media. Check the rights for files, fonts, and images. Use your own name and mark.

## First screen decisions

- [ ] Scenario and tone. Who opens the screen, what is their primary action, and which two qualities should the style convey?
- [ ] Color. Define background, surface, text, accent, focus, and error colors. Check contrast. See [the starter theme](apps/web/src/style.css).
- [ ] Typography and grid. Choose a font with the required scripts, a fallback, sizes, line heights, a spacing scale, and corner radii.
- [ ] Components. Cover default, hover, focus, pending, and error states for buttons and inputs. Check narrow screens and keyboard access.
- [ ] Logo. Record paths to source, light and dark versions, and favicon. Check legibility at 16×16.
- [ ] Icons. Record the set, source, size, stroke width, and accessible names for icon-only buttons.

## Landing page

Describe the product promise, the example above the fold, and the primary action. For each effect record its purpose, trigger, duration, and static frame for `prefers-reduced-motion`. Keep the message and action visible without animation. Check external requests, media size, and mobile behavior before importing code.
