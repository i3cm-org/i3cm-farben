# 0005 — Text colors follow a rule; pure black and white are the fallback

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-07 (point 5 added)

## Context

Surfaces of medium lightness can reach 4.5:1 neither with the dark nor with the light text color of a scheme. Shifting the surface would change the scheme's colors.

## Decision

1. On each filled role the text color with the higher contrast of text and inverse text applies.
2. If neither reaches 4.5:1, pure black or white applies; it always reaches at least 4.58:1 there.
3. No color is shifted to reach a contrast.
4. Disabled text holds 3:1 on paper.
5. Paper and the neutral text colors belong to the base scheme, per mode; a signal scheme has none of its own.

## Alternatives considered

- **Shifting the role color until the text fits:** changes notated colors and makes headers differ from the scheme.

## Consequences

Text contrast reaches 4.5:1 on every filled role without changing any color ([text colors](../developer/color-rules.md#text-colors)). A few roles show black or white text instead of the tinted text color.
