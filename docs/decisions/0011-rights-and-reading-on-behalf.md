# 0011 — Three profiles; resolved colors are readable for every account of the tenant

- Status: proposed
- Date: 2026-12-06

## Context

Every account needs the colors of the chosen scheme, but the kernel grants rights only through profiles. Assigning a read profile to every person by hand would be error-prone.

## Decision

1. Profiles for persons: reader (read schemes), designer (create and change own schemes and logos), admin (change the tenant's choice) ([profiles](../tenant-admin/README.md#profiles)).
2. Built-in schemes are changed only by the module itself on activation and upgrade. Its system account holds a profile of its own (keeper), which is assigned to no one else.
3. Until the kernel can give every account a profile of a mandatory module automatically, `resolve` reads the tenant's chosen schemes on behalf of the caller. The color values of the chosen schemes are not secret within the tenant.

## Alternatives considered

- **Read profile assigned by hand:** a person without it would see no colors.
- **Schemes in a parking room:** only administrators could read them.

## Consequences

Everyone gets colors without setup. Reading on behalf of the caller is an exception to rights coming only from profiles and is limited to the resolved values.

## Open questions

- Whether a read-only operation may read as the module's system account is not yet confirmed with the kernel; if not, a person without the reader profile gets no colors from the module and the frame keeps its fallback look.
- Which other actions (choosing among the alternatives, seeing the logo) a person without the reader profile may take; until settled, choosing requires the reader profile.
