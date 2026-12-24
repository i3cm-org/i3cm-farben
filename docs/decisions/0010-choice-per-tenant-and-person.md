# 0010 — The tenant chooses defaults and alternatives; each person chooses within them

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-24 (a person's choice is checked when it is saved)

## Context

People differ in what they can read and like, and tenants want a consistent look. The choice must work without a person doing anything, and high contrast must always be reachable.

## Decision

1. The tenant's choice is one configuration object: a default base scheme, the allowed alternatives, the signal scheme and a contrast scheme. New tenants start with standard as default, office and contrast as alternatives, and contrast as the contrast scheme, so each person can also reach it through high contrast. The other built-in base schemes (duet, vivid, rubric) are present but not allowed until the tenant allows them.
2. Each person chooses a scheme among the default and the allowed alternatives, a mode (system, light, dark) and high contrast. Without a setting, system and no high contrast apply.
3. The effective base scheme is, in this order: the contrast scheme if high contrast is on; the person's scheme if allowed; the tenant default; without configuration the newest edition of the standard family.
4. The signal scheme is always the tenant's, so signals mean the same for everyone.
5. Agents, drones and system accounts have no settings and use the tenant default.

## Alternatives considered

- **Free choice of any scheme per person:** the tenant could not keep a consistent look.
- **Signal scheme per person:** signals would look different to colleagues working on the same object.

## Consequences

High contrast overrides the allowed list ([effective choice](../tenant-admin/README.md#effective-choice)). A scheme that is neither the default nor allowed is refused when a person chooses it, by the same rule that decides which scheme applies ([`checkChoice`](../developer/operations.md#the-choice-of-a-person)). A choice made earlier is not checked again: when its permission is withdrawn it stays stored without effect, and the person can still change every other setting. A reference to an older edition of a built-in scheme resolves to the newest edition of its family (proposed, [decision 0018](0018-families-and-editions.md)).
