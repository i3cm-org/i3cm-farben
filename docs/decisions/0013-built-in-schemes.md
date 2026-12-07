# 0013 — Six base schemes and one signal scheme are built in

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-07 (rubric added, length 24 for all, open questions decided)

## Context

A tenant needs good schemes from the first minute, and only schemes whose values may be shipped freely.

## Decision

1. Built in are the base schemes standard, office, contrast, duet, vivid and rubric, and the signal scheme signal-standard ([list](../developer/types.md#built-in-schemes)). Rubric (family `rubric`, key `rubric-1`) brings deep, muted print tones without brand values.
2. Every built-in base scheme has 24 colors. Own schemes may have another length.
3. Standard, office and contrast are constructed from scratch, not taken over from a palette.
4. Standard is the default for new tenants; office and contrast are the allowed alternatives. Duet, vivid and rubric are shipped but not allowed by default ([decision 0010](0010-choice-per-tenant-and-person.md)).
5. Built-in values contain no brand colors; a brand color of a source palette was replaced.

## Alternatives considered

- **Shipping more palettes:** some candidate palettes have unclear terms of use; they are not shipped until that is settled.
- **Different lengths per built-in scheme:** recommended start numbers could not be computed as one set over all built-in schemes.

## Consequences

A fresh tenant holds seven built-in objects; every later edition of a family adds one ([decision 0018](0018-families-and-editions.md)). Further schemes can be added as new built-in families in a later release. Because all built-in base schemes have 24 colors, one set of recommended start numbers holds for all of them ([decision 0003](0003-wheel-by-similarity-and-start-numbers.md)).
