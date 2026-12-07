# 0016 — Check thresholds are fixed values of the module

- Status: proposed
- Date: 2026-12-06

## Context

If each scheme could set its own thresholds, a scheme could pass its checks by lowering them, and results of different schemes could not be compared.

## Decision

1. All thresholds of the checks are fixed values of the module, the same for every scheme ([list of checks](../developer/checks.md#list-of-checks)).
2. Norms (WCAG text 4.5:1, non-text 3:1) are violations; the other thresholds give warnings or notes.
3. The neighbor-step threshold (12) gives a warning in the normal view, per mode; in the deficiency views a step above 12 is only a note. The values are always named in the summary.
4. The deficiency views are computed per mode. Checks per pair report at most one finding per pair and check: the smallest value, with the mode and view in which it occurs. For two modules with the same start number only that fact is reported.

## Alternatives considered

- **Thresholds per scheme or per tenant:** checks could be weakened silently.

## Consequences

Results are comparable across schemes and tenants. A change of a threshold is a module release and is named in the release notes.
