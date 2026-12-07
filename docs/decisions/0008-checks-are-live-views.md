# 0008 — Checks are live views and never block saving

- Status: proposed
- Date: 2026-12-06

## Context

Designers need to see at once whether a change breaks contrast or makes modules hard to tell apart. A stored report would be out of date after the next change.

## Decision

1. Every check computes from the current state of the scheme and of the installed modules; nothing is stored.
2. Check results never block saving or choosing a scheme; only broken structure is rejected.

## Alternatives considered

- **Reject schemes that miss a threshold:** a designer could not save intermediate steps, and a module installed later could make a saved scheme invalid.

## Consequences

Findings are always current ([checks](../developer/checks.md)). A tenant can choose a scheme with warnings; the findings stay visible.
