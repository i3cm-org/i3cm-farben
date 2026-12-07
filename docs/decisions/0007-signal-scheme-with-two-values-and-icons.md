# 0007 — A signal scheme has 16 classes with two values each and an icon

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-07 (open question recorded)

## Context

Signals such as ok, warning or error must mean the same in every module. Text in a signal color must be readable, and the color alone must never carry the meaning.

## Decision

1. A signal scheme has 16 fixed classes, the same for all modules.
2. Each class has a signal color (at least 3:1 against paper, for icons and borders) and a signal text color computed by rule (at least 4.5:1 on paper and on the signal surface).
3. Signal surfaces are mixed in linear light.
4. Each class has its own icon; two classes with the same icon are an error.
5. Signals are never placed on a module header.

## Alternatives considered

- **One value per class:** a color strong enough for an icon is often too light for text, and the reverse.
- **Signals colored per module:** the same state would look different in each module.

## Consequences

Signals read the same everywhere. Under color vision deficiencies some classes come close in color; the icon tells them apart. A signal scheme has no paper of its own and is always resolved together with a base scheme ([signal scheme](../developer/color-rules.md#signal-scheme)).

## Open questions

- The threshold in point 2 for the signal color (at least 3:1 against paper for every class) is proposed, not yet accepted, and so is an additional minimum lightness for the light classes warning, hint and overdue. Until decided, 3:1 is what the check reports, and the module's rules contain no minimum lightness.
