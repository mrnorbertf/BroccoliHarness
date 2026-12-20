---
name: broccoli-scrolltide
description: Design and test a scroll-driven product demonstration for a landing page or documentation.
license: MIT
metadata:
  parent: scrolltide-ai-studio
---

# Scroll demonstration

`--scope landing` includes `ui`. Read the page's DESIGN.md, [tokens and components](../broccoli-tailwind-design-system/SKILL.md), and [accessibility guidance](../broccoli-better-accessibility/SKILL.md). Report Base UI components, tokens, states, and focus order for `--ds`.

## Scenario

Name the audience, first action, and one change motion will explain. Describe the opening, transition, and result. Use a still if it conveys the same message.

A [task monitor](../../dashboard/DESIGN.md) landing could show a route, advance to verification, and reveal a blocker beside that stage. Use `paper`, `leaf`, and `focus`. Indicate blockage with an icon and text. Keep the monitor link available from the start and its live status visible without scrolling.

## Implementation

1. Put heading, explanation, outcome, and main action in reading order. Build the illustration from project components or licensed local materials. Avoid importing Scrolltide builds and assets. On media failure, keep explanation and action available.
2. Map illustration motion to section position using one progress value from 0 to 1. Reversing scroll restores the same frame. Recompute bounds on resize. Use normal document flow when the viewport is too short.
3. Preserve native scrolling and anchor navigation. Leave focus stable. Under `prefers-reduced-motion: reduce`, show the final frame with explanation immediately, remove pinning, and remove surplus scroll height.

## Verification

Use [isolated headless Chromium](../../CONTEXT.md#agent-browser) in project Playwright at 390 and 1440 px with normal and reduced motion.

- Capture 0, 25, 50, 75, and 100% scroll. For brief scenes check their exact start, transition, and end. Check clipping, overflow, empty space, and unpinning.
- Test Tab, Shift+Tab, Page Down, and Page Up. Verify visible focus and single activation with Enter. Test reverse scroll, media failure, and recovery.
- Rerun after fixes. Report tested widths and modes, artifact paths, and gaps for `--ds`.

## Provenance

Adapted for Broccoli from [scrolltide-ai-studio](https://github.com/scrolltide/ai-studio-skill/blob/c8f31ea93ee21ffc1531f7acdcc9a76d9775f062/skills/scrolltide-ai-studio/SKILL.md) · Scrolltide · [MIT for instructions](../../licenses/scrolltide.md).
