# 0017 — Icons use colors only through the scheme's variables

- Status: accepted
- Date: 2026-12-06

## Context

Icons with fixed colors ignore the chosen scheme, dark mode and high contrast.

## Decision

1. SVG icons use only `currentColor`, `none` and the scheme's CSS custom properties.
2. Fixed color values in icons are invalid.

## Alternatives considered

- **Fixed icon colors:** icons would break in dark mode and high contrast.

## Consequences

Icons follow every scheme and mode without extra work.

## Open questions

- Whether the kernel's type compiler or the module's own check enforces the rule.
- The scheme's custom properties only reach icons that are embedded inline; how the frame embeds icons is still being agreed ([colors in icons](../developer/ui.md#colors-in-icons)).
