# 0016 — Check thresholds are fixed values of the module

- Status: proposed
- Date: 2026-12-06

## Context

If each scheme could set its own thresholds, a scheme could pass its checks by lowering them, and results of different schemes could not be compared.

## Decision

1. All thresholds of the checks are fixed values of the module, the same for every scheme.
2. Norms (WCAG text 4.5:1, non-text 3:1) are violations; the other thresholds give warnings or notes.
3. The neighbor-step threshold (12) applies to the normal view in light and dark; the deficiency views are reported as notes.

## Alternatives considered

- **Thresholds per scheme or per tenant:** checks could be weakened silently.

## Consequences

Results are comparable across schemes and tenants. A change of a threshold is a module release and is named in the release notes.
