# Documentation

Reference documentation of the `colors` module of i3cm.

> **Status: planned.** The module is designed but not built yet. The `main` branch
> holds no module code so far. Every page here describes the planned design and is
> marked *planned*. The pages are updated as the parts are built, and each part is
> then marked as built. The design is in review, so names and details may still change.

## Where to start

| You want to | Read |
|---|---|
| Understand what the module does and how its parts fit together | [architecture.md](architecture.md), then [decisions/](decisions/README.md) for why |
| Learn the types and their attributes | [developer/types.md](developer/types.md) |
| Call the module from a program, an agent or another module | [developer/operations.md](developer/operations.md) |
| Know exactly how colors are computed | [developer/color-rules.md](developer/color-rules.md) |
| Read the results of the checks | [developer/checks.md](developer/checks.md) |
| Apply a scheme in a user interface or write an icon | [developer/ui.md](developer/ui.md) |
| Run an instance with the module | [operator/README.md](operator/README.md) |
| Choose the schemes of a tenant, grant rights | [tenant-admin/README.md](tenant-admin/README.md) |

## In one paragraph

A **color scheme** is an object with rules. Every visible color value is computed from those
rules: the shades, the roles such as surface or header, the text colors, the dark variant, the
sRGB values and the check results. There are two kinds of scheme:

- A **base scheme** is a color wheel ordered by similarity. A module is told apart from other
  modules by its *start number* on the wheel.
- A **signal scheme** gives 16 signal classes, such as *ok*, *warning* and *error*, a color, a
  text color and an icon each.

Built-in schemes are read-only; to change one, clone it. The module checks every scheme as a
live view: text contrast, surfaces that are hard to tell apart, distance between the colors of
the installed modules, appearance under color vision deficiencies, and values clipped to the
sRGB gamut. A tenant chooses a default scheme and the alternatives its people may choose from.
Each person chooses their own scheme, light, dark or system mode, and high contrast.

## Requirements

- **Kernel:** i3cm kernel 0.12 or later (*planned*). The module uses three things the 0.12
  kernel brings: module-tenant configuration, settings per person and module, and module start
  numbers in the manifest.
- **Mandatory (*planned*):** The module is to be a mandatory module, active in every tenant.

The kernel's documentation explains the concepts these pages build on:
[architecture](https://github.com/i3cm-org/i3cm-base/blob/main/docs/architecture.md),
[type notation and views](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/types.md),
[module repos and WebAssembly code](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/modules.md),
[browser UI](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/ui.md) and the
[REST API](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/api.md).
