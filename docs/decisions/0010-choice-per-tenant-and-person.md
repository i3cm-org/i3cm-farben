# 0010 — The tenant chooses defaults and alternatives; each person chooses within them

- Status: accepted
- Date: 2026-12-06

## Context

People differ in what they can read and like, and tenants want a consistent look. The choice must work without a person doing anything, and high contrast must always be reachable.

## Decision

1. The tenant's choice is one configuration object: a default base scheme, the allowed alternatives, the signal scheme and a contrast scheme.
2. Each person chooses a scheme among the default and the allowed alternatives, a mode (system, light, dark) and high contrast.
3. The effective base scheme is, in this order: the contrast scheme if high contrast is on; the person's scheme if allowed; the tenant default; without configuration the newest edition of the standard family.
4. The signal scheme is always the tenant's, so signals mean the same for everyone.
5. Agents, drones and system accounts have no settings and use the tenant default.

## Alternatives considered

- **Free choice of any scheme per person:** the tenant could not keep a consistent look.
- **Signal scheme per person:** signals would look different to colleagues working on the same object.

## Consequences

High contrast overrides the allowed list. A reference to an older edition of a built-in scheme resolves to the newest edition of its family (proposed).

## Open questions

- Which schemes are the allowed alternatives by default (proposed: office, contrast, duet, vivid).
