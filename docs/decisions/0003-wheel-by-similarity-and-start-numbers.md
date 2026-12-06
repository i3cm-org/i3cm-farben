# 0003 — A base scheme is a color wheel ordered by similarity; modules differ by start number

- Status: accepted
- Date: 2026-12-06

## Context

Each module needs a color of its own that differs from the other visible modules, in every scheme a tenant may choose, and also under color vision deficiencies.

## Decision

1. A base scheme is a closed wheel of colors (24 in the built-in schemes); neighboring numbers are similar, and after the last comes 0.
2. A module has a start number, set by the module developer in its manifest. It is a place on the wheel, not a color.
3. The neighbors of the start number serve as gentle variants of the module color.
4. Recommended start numbers are computed over the built-in schemes, including the color vision deficiency views; a check shows the distance between the modules actually installed.

## Alternatives considered

- **A fixed color per module:** would not follow the tenant's scheme.
- **A regular grid of start numbers:** under deuteranopia, numbers four places apart come very close in some schemes.

## Consequences

A module keeps its place when the scheme changes. With more than six modules shown at once, icon and name must tell modules apart.

## Open questions

- Which start numbers the mandatory modules use.
