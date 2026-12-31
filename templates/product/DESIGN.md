# __PRODUCT__ Visual Style

Use the first scenario in the [project profile](docs/project-profile.md) to make the decisions below before designing the screen. For each reference, record what serves the user and what you will adapt.

## Component system

Use [shadcn/ui](https://ui.shadcn.com/) with Base UI and Tailwind 4. Check the [public design module](apps/web/src/design-system/index.ts) and its live catalog at `/?catalog` first. Keep [primitive adapters](apps/web/src/components/ui) behind the module. Run `pnpm dlx shadcn@latest add dialog` from `apps/web` when a dialog is needed. Review the diff and preserve local variants. The [configuration](apps/web/components.json) uses base-nova and the @/ alias for src.

Map brand choices to semantic roles in [style.css](apps/web/src/style.css). Paper supplies the background and leaf supplies primary and ring. Keep visible focus and test foreground contrast across states.

For AI interfaces, start with [AI Elements](https://ui.shadcn.com/docs/ai-elements). Add only the components the scenario needs. Test streaming, cancellation, failure and retry with keyboard access and concise status announcements. The official [shadcn skill](https://ui.shadcn.com/docs/skills) is an optional installation for coding agents.

## Catalog and page templates

The catalog renders the same exports as the product. Paper uses the product's semantic tokens. Dusk gives the same components a scoped second theme. Change the tokens before adding style exceptions to a feature.

| Level | Example | When to use it |
| --- | --- | --- |
| Foundation | Color roles, type, spacing, focus and motion | Name the purpose of a value shared across components. |
| Atom | `Button`, `Status` | Use native behavior and visible labels for actions and outcomes. |
| Composed control | `TextField` | Keep the field, label, hint and error in one component. |
| Section | `Section` | Give each region one heading and one job. |
| Layout | `Workspace`, `StudioLayout` | Keep navigation and content in a consistent order. |
| Page | Document workspace example | Show the actual content, actions, failure and outcome together. |

The workspace preview keeps the scene outline and its title form together. Narrow panes place the form below the outline. Add a scene to see the title become a row. The brief highlight identifies where it landed. Replay leaves the scene and keyboard focus intact. Reduced motion leaves the settled row visible immediately. The example uses synthetic data and resets on reload.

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
