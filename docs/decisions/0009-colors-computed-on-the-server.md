# 0009 — Colors are computed on the server in WebAssembly; the frame only applies them

- Status: proposed
- Date: 2026-12-06
- Updated: 2026-12-07 (point 2 worded more carefully; etag as parameter)

## Context

Colors must be the same for people, agents and other modules, and the same on every host. Computing them in each browser would duplicate the rules and could differ between browsers.

## Decision

1. All shades, roles, text colors, dark values, sRGB values and checks are computed in the module's WebAssembly component.
2. The computation is designed to be deterministic: it uses no clock, no random numbers, no hash-map order and no mathematical functions of the host. Reference tests verify the rounded results ([determinism](../architecture.md#determinism)).
3. Derived values are not stored; each resolution computes from the notated values.
4. The frame receives final values and sets them as CSS custom properties.

## Alternatives considered

- **Computing in the browser:** rules in two languages, results not available to agents, possible differences between browsers.
- **Storing derived values:** they would have to be kept in sync with every change of a scheme or a rule.

## Consequences

One implementation serves every caller. The browser caches the result under an etag and passes it to the next call; if nothing changed, the answer is only "unchanged" ([resolve](../developer/operations.md#resolve)). A change of a rule raises a version number and is named in the release notes.
