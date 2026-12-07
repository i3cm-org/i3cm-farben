# 0003 — A base scheme is a color wheel ordered by similarity; modules differ by start number

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-07 (recommended sets and the assignment of the mandatory modules decided)

## Context

Each module needs a color of its own that differs from the other visible modules, in every scheme a tenant may choose, and also under color vision deficiencies.

## Decision

1. A base scheme is a closed wheel of colors (24 in the built-in schemes); neighboring numbers are similar, and after the last comes 0.
2. A module has a start number, set by the module developer in its manifest. It is a place on the wheel, not a color and not a profile color: the module looks different in each scheme but keeps its place.
3. The neighbors of the start number serve as gentle variants of the module color.
4. Recommended sets of start numbers are computed over the six built-in base schemes, in light and dark, each in the normal view and under deuteranopia, protanopia and tritanopia ([table](../developer/color-rules.md#start-numbers)). They are recommendations for module developers; the module only checks the distance between the modules actually installed ([checks](../developer/checks.md)).
5. The mandatory modules and `projects` use the best set for six modules: `tasks` 1, `dms` 4, `projects` 9, `mail` 12, `text` 17, `colors` 22. Its smallest ΔE is 2.3.

## Alternatives considered

- **A fixed color per module:** would not follow the tenant's scheme.
- **A regular grid of start numbers:** under deuteranopia, numbers four places apart come very close in some schemes. For six modules the grid 0, 4, …, 20 reaches a smallest ΔE of only 1.0, the chosen set 2.3.

## Consequences

A module keeps its place when the scheme changes. Even the chosen assignment stays below a ΔE of 3 for some pairs, so in single schemes the check of start numbers under color vision deficiencies gives warnings ([details](../developer/color-rules.md#start-numbers-of-the-mandatory-modules)). Every further module lowers the smallest distance (best set for eight: 0.8). With six or more modules shown at once, icon and name must tell modules apart.
