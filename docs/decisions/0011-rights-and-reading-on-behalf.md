# 0011 — Three profiles; resolved colors are readable for every account of the tenant

- Status: accepted
- Date: 2026-12-06
- Updated: 2026-12-20 (reading as the module's account in a data source settled; open questions closed)

## Context

Every account needs the colors of the chosen scheme, but the kernel grants rights only through profiles. Assigning a read profile to every person by hand would be error-prone.

## Decision

1. Profiles for persons: reader (read schemes), designer (create and change own schemes and logos), admin (change the tenant's choice) ([profiles](../tenant-admin/README.md#profiles)).
2. Built-in schemes are changed only by the module itself on activation and upgrade. Its system account holds a profile of its own (keeper), which is assigned to no one else.
3. Until the kernel can give every account a profile of a mandatory module automatically, `resolve` reads the tenant's chosen schemes on behalf of the caller: a read-only operation (`dataSource`) that lists the module's system account in `impersonates` acts as that account, and the kernel keeps its handle read-only. The person's settings, schemes named in the parameters and the logo are read with the caller's own access. The answer names the id, version, key and title of the chosen schemes beside their values. None of this is secret within the tenant.

## Alternatives considered

- **Read profile assigned by hand:** a person without it would see no colors.
- **Schemes in a parking room:** only administrators could read them.

## Consequences

Everyone gets colors without setup. Reading on behalf of the caller is an exception to rights coming only from profiles and is limited to the answer of `resolve`: the resolved values and the id, version, key and title of the chosen schemes.

Choosing a scheme and seeing a logo require the reader profile. The choice is read with the person's own access, so a person who loses the profile loses the effect of their choice: the tenant's default applies to them, without a logo, until they have the profile again.
