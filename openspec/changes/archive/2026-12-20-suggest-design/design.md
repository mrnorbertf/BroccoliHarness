## Context

The user needs one informed choice. Preserve the service catalog, offline create, and existing profile. The generator is text-based and adds no app screens.

## Decisions

- Use a local brief to show three options with domains, guide links, and differences. After the user chooses, request and validate one Markdown guide before creating the project. Suggest lists options without creating files. In chat, the agent interprets the brief, explains tradeoffs, and passes the chosen ID via create with --brief and --reference. Init accepts a prompt or --brief. Support keyboard entry, explicit skip, and retry after an invalid choice.
- Match Russian and English keywords locally without providers. Offer varied options for an unfamiliar brief and clarify in chat. The profile needs only design.guide and design.sites. Planning and domain presence alone do not authorize a request.
- Use allowlisted IDs and HTTPS paths on shadcn.io, with no credentials, redirects, or user-controlled parameters. Set a timeout and size limit. Check type, UTF-8, domain, and color tokens before creating the directory. On failure offer retry or a local file. Store received text as data in docs/design-reference.md.
- In DESIGN.md connect the reference with the first action, hierarchy, states, and mobile layout. Pick contrasting text. Keep the system font's Cyrillic support, original branding, visible focus, and a static mode. Refine choices with the user. Apply tokens to CSS when implementing a screen and keep the starter leaf/paper theme.
- The manual path provides a rollback. The schema and project dependencies are unchanged.

## Verification

Synthetic responses cover boundaries, repeated runs, and brief privacy. Check an actual selected guide separately in a temporary project. Core CI stays independent of the external catalog.
