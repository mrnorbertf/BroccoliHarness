# Native monitor compatibility

[Proposal](proposal.md) · [Design](design.md)

Keep the [monitor guide](../../.agents/dashboard/DESIGN.md) and existing dashboard CSS tokens. The read-only client uses the native loopback server. A compact 292px rail and 740px reading column let operators compare tasks while reading a single result. At phone widths switch between the list and detail. Keep the system type scale, neutral rails, semantic statuses with text, Base UI controls and visible keyboard focus.

Find a checkpoint with the keyboard, recover from an empty search by resetting filters and open the intended task. Check both widths and reduced motion. A failed poll must preserve the last snapshot until the next successful response. Reload should recover stored workflow data. Search remains temporary.
