# 0006 — Dark mode is derived by rule, with a lock per color

- Status: accepted
- Date: 2026-12-06

## Context

Every scheme must work in light and dark mode. Maintaining two full sets of values doubles the work and lets them drift apart.

## Decision

1. The dark base color is derived from the light one by a rule in L and C.
2. In dark mode, lighter and darker swap their roles.
3. A lock per color replaces the rule with own dark values.

## Alternatives considered

- **Two independent sets of values:** double maintenance; light and dark would drift apart.

## Consequences

Each scheme always brings both modes. Exceptions remain possible per color.
