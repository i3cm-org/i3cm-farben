# 0004 — Fixed roles are built from six shade rules

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-07 (hover and pressed, row hover and focus decided)

## Context

Every module needs the same kinds of colors: surface, selection, header, hover, pressed, border, text, row hover, focus. If each scheme defined these freely, schemes could not be compared or checked the same way.

## Decision

1. Each base scheme has six shade rules, from much lighter to much darker, defined in OKLCH.
2. The nine roles and the rule each role uses are fixed for all schemes ([table](../developer/color-rules.md#roles)).
3. Hover and pressed move away from the header's text color, so the text color does not change and contrast rises.
4. Row hover is the midpoint of surface and selected in lightness and chroma. It is a filled role with a text color of its own.
5. Focus is the same value as border.

## Alternatives considered

- **Roles as free attributes per scheme:** many more values to maintain; checks would vary between schemes.
- **Hover and pressed toward the header's text color:** contrast would fall on hover, and the text color might have to switch.
- **Row hover by a seventh shade rule:** one more value to notate per scheme; the midpoint always lies between the two visible colors.

## Consequences

A scheme is a small set of notated values. All roles follow from the rules and can be checked automatically. Row hover is computed from the reported values of surface and selected, after clipping, so it depends on them.
