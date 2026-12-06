# 0004 — Fixed roles are built from six shade rules

- Status: accepted
- Date: 2026-12-06

## Context

Every module needs the same kinds of colors: surface, selection, header, hover, pressed, border, text. If each scheme defined these freely, schemes could not be compared or checked the same way.

## Decision

1. Each base scheme has six shade rules, from much lighter to much darker, defined in OKLCH.
2. The roles and the rule each role uses are fixed for all schemes.
3. Hover and pressed move away from the header's text color, so the text color does not change and contrast rises.

## Alternatives considered

- **Roles as free attributes per scheme:** many more values to maintain; checks would vary between schemes.

## Consequences

A scheme is a small set of notated values. All roles follow from the rules and can be checked automatically.

## Open questions

- Point 3 (hover and pressed move away from the header's text color) is proposed, not yet accepted.
- Two further roles, row hover and focus, are not yet fixed.
