# 0013 — Five base schemes and one signal scheme are built in

- Status: accepted
- Date: 2026-12-06

## Context

A tenant needs good schemes from the first minute, and only schemes whose values may be shipped freely.

## Decision

1. Built in are the base schemes standard, office, contrast, duet and vivid, and the signal scheme signal-standard.
2. Standard is the default for new tenants.
3. Built-in values contain no brand colors; a brand color of a source palette was replaced.

## Alternatives considered

- **Shipping more palettes:** some candidate palettes have unclear terms of use; they are not shipped until that is settled.

## Consequences

Each tenant holds six built-in objects per edition. Further schemes can be added as new built-in families in a later release.

## Open questions

- Whether one more base scheme, derived from a measured print palette without brand values, is shipped.
- Whether all built-in base schemes keep the same length of 24.
