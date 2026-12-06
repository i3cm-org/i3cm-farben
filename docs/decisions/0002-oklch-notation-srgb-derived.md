# 0002 — Colors are notated in OKLCH; sRGB is derived and clipping is reported

- Status: accepted
- Date: 2026-12-06

## Context

Shade rules need a color space in which equal steps look like equal steps and in which lightness can be changed without shifting the hue. Screens show sRGB, and not every OKLCH value fits into it.

## Decision

1. All colors are notated in OKLCH (lightness L, chroma C, hue h).
2. sRGB values are always derived, never stored.
3. A value outside sRGB keeps L and h; C is reduced, and every reduction is reported.

## Alternatives considered

- **Notation in sRGB or HSL:** lightness steps are uneven across hues; rules would need correction per hue.
- **Silent gamut mapping:** a designer would not see that a value differs from what was notated.

## Consequences

Rules are simple formulas in L and C. Designers see every clipped value in the checks. Values are computed, never estimated.
