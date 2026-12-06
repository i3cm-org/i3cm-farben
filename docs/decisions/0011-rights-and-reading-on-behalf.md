# 0011 — Three profiles; resolved colors are readable for every account of the tenant

- Status: proposed
- Date: 2026-12-06

## Context

Every account needs the colors of the chosen scheme, but the kernel grants rights only through profiles. Assigning a read profile to every person by hand would be error-prone.

## Decision

1. Profiles: reader (read schemes), designer (create and change own schemes and logos), admin (change the tenant's choice).
2. Built-in schemes are changed only by the module itself on activation and upgrade.
3. Until the kernel can give every account a profile of a mandatory module automatically, `resolve` reads the tenant's chosen schemes on behalf of the caller. The color values of the chosen schemes are not secret within the tenant.

## Alternatives considered

- **Read profile assigned by hand:** a person without it would see no colors.
- **Schemes in a parking room:** only administrators could read them.

## Consequences

Everyone gets colors without setup. Reading on behalf of the caller is an exception to rights coming only from profiles and is limited to the resolved values.

## Open questions

- Which other actions (choosing among the alternatives, seeing the logo) a person without the reader profile may take; until settled, choosing requires the reader profile.
