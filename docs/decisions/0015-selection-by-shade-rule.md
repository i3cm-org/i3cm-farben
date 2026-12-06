# 0015 — The selection color comes from a shade rule, not from mixing

- Status: accepted
- Date: 2026-12-06

## Context

A selected row must stand out from the surface and keep readable text. Mixing the module color over the paper at a fixed share gives too little difference for light colors and too much for dark ones.

## Decision

1. The selected role uses the shade rule lighter (dark mode: darker).
2. Mixing in linear light is used only for signal surfaces (10 % light, 6 % dark).

## Alternatives considered

- **Mixing 16 % of the module color over paper:** uneven distance from the surface across the wheel.

## Consequences

Selection and surface keep a checked minimum distance (ΔE ≥ 5) for every color.
