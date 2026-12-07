# 0014 — The whole frame carries one base scheme; modules differ by start number

- Status: proposed
- Date: 2026-12-06

## Context

The kernel's module configuration has a color scheme attribute for every module. If each module used its own scheme, pages with several modules would mix schemes, and the checks of start numbers would lose their meaning.

## Decision

1. The whole frame carries one base scheme at a time: the person's effective scheme.
2. A module is told apart only by its start number.
3. The color scheme attribute is evaluated only in this module's own configuration, as the tenant's default.

## Alternatives considered

- **A scheme per module:** inconsistent pages; module colors could collide unchecked.

## Consequences

Module developers choose a start number, not colors ([start numbers](../developer/color-rules.md#start-numbers)). The color scheme attribute of other modules' configurations has no effect.
